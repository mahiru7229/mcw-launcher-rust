use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ReviewStatus {
    #[default]
    Unreviewed,
    AiDraft,
    Approved,
    Flagged,
}

impl ReviewStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Unreviewed => "Unreviewed",
            Self::AiDraft => "AI Draft",
            Self::Approved => "Approved",
            Self::Flagged => "Flagged",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ReviewEntry {
    #[serde(default)]
    pub status: ReviewStatus,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ReviewFile {
    locale: String,
    #[serde(default)]
    entries: BTreeMap<String, ReviewEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LangMeta {
    pub locale: String,
    pub name: String,
    #[serde(default = "default_version")]
    pub version: u32,
}

fn default_version() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct LangFileRaw {
    meta: LangMeta,
    #[serde(default)]
    translations: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QaSeverity {
    Error,
    Warning,
    Info,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QaIssue {
    pub severity: QaSeverity,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct TranslationRow {
    pub key: String,
    pub group: String,
    pub en: String,
    pub vi: String,
    pub original_vi: String,
    pub status: ReviewStatus,
    pub note: String,
    pub issues: Vec<QaIssue>,
}

impl TranslationRow {
    pub fn has_error(&self) -> bool {
        self.issues.iter().any(|i| i.severity == QaSeverity::Error)
    }

    pub fn has_issue(&self) -> bool {
        self.issues
            .iter()
            .any(|i| matches!(i.severity, QaSeverity::Error | QaSeverity::Warning))
    }

    pub fn is_same_as_en(&self) -> bool {
        !self.en.trim().is_empty() && self.en == self.vi
    }

    pub fn refresh_qa(&mut self) {
        self.issues = check_translation_qa(&self.en, &self.vi);
    }
}

#[derive(Debug, Clone, Default)]
pub struct TranslationStats {
    pub total: usize,
    pub translated: usize,
    pub approved: usize,
    pub ai_draft: usize,
    pub flagged: usize,
    pub unreviewed: usize,
    pub qa_errors: usize,
    pub qa_warnings: usize,
    pub same_as_en: usize,
}

pub struct TranslationStore {
    pub lang_dir: PathBuf,
    pub locale: String,
    pub meta: LangMeta,
    pub rows: Vec<TranslationRow>,
    pub groups: Vec<String>,
}

impl TranslationStore {
    pub fn load(lang_dir: &Path, locale: &str) -> io::Result<Self> {
        let en_path = lang_dir.join("en-US.json");
        let target_path = lang_dir.join(format!("{locale}.json"));

        let en_raw = fs::read_to_string(&en_path)?;
        let en_keys = extract_ordered_translation_keys(&en_raw).map_err(io::Error::other)?;
        let en_parsed: LangFileRaw = serde_json::from_str(&en_raw)
            .map_err(|e| io::Error::other(format!("Invalid en-US.json: {e}")))?;

        let (meta, vi_map) = if target_path.is_file() {
            let vi_raw = fs::read_to_string(&target_path)?;
            let parsed: LangFileRaw = serde_json::from_str(&vi_raw)
                .map_err(|e| io::Error::other(format!("Invalid {locale}.json: {e}")))?;
            (parsed.meta, parsed.translations)
        } else {
            (
                LangMeta {
                    locale: locale.to_string(),
                    name: "Tiếng Việt - Việt Nam".to_string(),
                    version: 1,
                },
                BTreeMap::new(),
            )
        };

        let review_map = load_review_map(lang_dir, locale);

        let mut rows = Vec::with_capacity(en_keys.len());
        let mut group_set = HashSet::new();

        for key in en_keys {
            let en = en_parsed
                .translations
                .get(&key)
                .cloned()
                .unwrap_or_default();
            let vi = vi_map.get(&key).cloned().unwrap_or_default();
            let review = review_map.get(&key);
            let status = review.map(|r| r.status).unwrap_or(ReviewStatus::Unreviewed);
            let note = review.map(|r| r.note.clone()).unwrap_or_default();
            let group = key_group(&key);
            group_set.insert(group.clone());
            let issues = check_translation_qa(&en, &vi);
            rows.push(TranslationRow {
                key,
                group,
                en,
                original_vi: vi.clone(),
                vi,
                status,
                note,
                issues,
            });
        }

        let mut groups: Vec<String> = group_set.into_iter().collect();
        groups.sort();

        Ok(Self {
            lang_dir: lang_dir.to_path_buf(),
            locale: locale.to_string(),
            meta,
            rows,
            groups,
        })
    }

    pub fn stats(&self) -> TranslationStats {
        let mut s = TranslationStats {
            total: self.rows.len(),
            ..Default::default()
        };
        for r in &self.rows {
            if !r.vi.trim().is_empty() {
                s.translated += 1;
            }
            match r.status {
                ReviewStatus::Approved => s.approved += 1,
                ReviewStatus::AiDraft => s.ai_draft += 1,
                ReviewStatus::Flagged => s.flagged += 1,
                ReviewStatus::Unreviewed => s.unreviewed += 1,
            }
            if r.has_error() {
                s.qa_errors += 1;
            } else if r.has_issue() {
                s.qa_warnings += 1;
            }
            if r.is_same_as_en() {
                s.same_as_en += 1;
            }
        }
        s
    }

    pub fn save_all(&self) -> io::Result<()> {
        let target_path = self.lang_dir.join(format!("{}.json", self.locale));
        let json = serialize_lang_pack(&self.meta, &self.rows)?;
        atomic_write_text(&target_path, &json)?;

        let review_path = review_sidecar_path(&self.lang_dir, &self.locale);
        let mut entries = BTreeMap::new();
        for r in &self.rows {
            if r.status != ReviewStatus::Unreviewed || !r.note.trim().is_empty() {
                entries.insert(
                    r.key.clone(),
                    ReviewEntry {
                        status: r.status,
                        note: r.note.clone(),
                    },
                );
            }
        }
        let review_file = ReviewFile {
            locale: self.locale.clone(),
            entries,
        };
        let review_json = serde_json::to_string_pretty(&review_file)
            .map_err(|e| io::Error::other(e.to_string()))?;
        atomic_write_text(&review_path, &format!("{review_json}\n"))?;
        Ok(())
    }
}

pub fn key_group(key: &str) -> String {
    match key.split_once('.') {
        Some((prefix, _)) if !prefix.trim().is_empty() => prefix.trim().to_string(),
        _ => "general".to_string(),
    }
}

pub fn review_sidecar_path(lang_dir: &Path, locale: &str) -> PathBuf {
    lang_dir.join(format!(".{locale}.review.json"))
}

fn load_review_map(lang_dir: &Path, locale: &str) -> BTreeMap<String, ReviewEntry> {
    let path = review_sidecar_path(lang_dir, locale);
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<ReviewFile>(&raw).ok())
        .map(|f| f.entries)
        .unwrap_or_default()
}

/// Preserves exact key order of `en-US.json`'s `translations` object.
pub fn extract_ordered_translation_keys(raw_json: &str) -> Result<Vec<String>, String> {
    struct OrderedKeysVisitor;
    impl<'de> serde::de::Visitor<'de> for OrderedKeysVisitor {
        type Value = Vec<String>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a map of translation keys")
        }
        fn visit_map<A: serde::de::MapAccess<'de>>(
            self,
            mut map: A,
        ) -> Result<Self::Value, A::Error> {
            let mut keys = Vec::new();
            while let Some((k, _)) = map.next_entry::<String, serde::de::IgnoredAny>()? {
                keys.push(k);
            }
            Ok(keys)
        }
    }
    struct RootVisitor;
    impl<'de> serde::de::Visitor<'de> for RootVisitor {
        type Value = Vec<String>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a language pack JSON object")
        }
        fn visit_map<A: serde::de::MapAccess<'de>>(
            self,
            mut map: A,
        ) -> Result<Self::Value, A::Error> {
            let mut keys = Vec::new();
            while let Some(field) = map.next_key::<String>()? {
                if field == "translations" {
                    struct Wrap;
                    impl<'de> serde::de::DeserializeSeed<'de> for Wrap {
                        type Value = Vec<String>;
                        fn deserialize<D: serde::Deserializer<'de>>(
                            self,
                            deserializer: D,
                        ) -> Result<Self::Value, D::Error> {
                            deserializer.deserialize_map(OrderedKeysVisitor)
                        }
                    }
                    keys = map.next_value_seed(Wrap)?;
                } else {
                    let _: serde::de::IgnoredAny = map.next_value()?;
                }
            }
            Ok(keys)
        }
    }
    let mut de = serde_json::Deserializer::from_str(raw_json);
    serde::Deserializer::deserialize_map(&mut de, RootVisitor).map_err(|e| e.to_string())
}

/// Deterministic 2-space UTF-8 JSON serializer preserving exact row order (matches Python/repo `lang/*.json`).
pub fn serialize_lang_pack(meta: &LangMeta, rows: &[TranslationRow]) -> io::Result<String> {
    let mut out = String::with_capacity(rows.len() * 80);
    let meta_locale = serde_json::to_string(&meta.locale).map_err(io::Error::other)?;
    let meta_name = serde_json::to_string(&meta.name).map_err(io::Error::other)?;
    out.push_str("{\n  \"meta\": {\n");
    out.push_str(&format!("    \"locale\": {meta_locale},\n"));
    out.push_str(&format!("    \"name\": {meta_name},\n"));
    out.push_str(&format!("    \"version\": {}\n", meta.version));
    out.push_str("  },\n  \"translations\": {\n");
    for (idx, row) in rows.iter().enumerate() {
        let k = serde_json::to_string(&row.key).map_err(io::Error::other)?;
        let v = serde_json::to_string(&row.vi).map_err(io::Error::other)?;
        let comma = if idx + 1 < rows.len() { "," } else { "" };
        out.push_str(&format!("    {k}: {v}{comma}\n"));
    }
    out.push_str("  }\n}\n");
    Ok(out)
}

fn atomic_write_text(dest: &Path, content: &str) -> io::Result<()> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = dest.with_extension("json.tmp");
    fs::write(&tmp, content.as_bytes())?;
    for attempt in 0..=5 {
        match fs::rename(&tmp, dest) {
            Ok(()) => return Ok(()),
            Err(e) if attempt < 5 && e.kind() == io::ErrorKind::PermissionDenied => {
                std::thread::sleep(Duration::from_millis(20 * (attempt as u64 + 1)));
            }
            Err(e) => {
                let _ = fs::remove_file(&tmp);
                return Err(e);
            }
        }
    }
    Ok(())
}

pub fn extract_placeholders(text: &str) -> Vec<String> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"\{[a-zA-Z0-9_]+\}|%[sd]").unwrap());
    let mut out: Vec<String> = re.find_iter(text).map(|m| m.as_str().to_string()).collect();
    out.sort();
    out
}

pub fn check_translation_qa(en: &str, vi: &str) -> Vec<QaIssue> {
    let mut issues = Vec::new();
    if vi.trim().is_empty() {
        issues.push(QaIssue {
            severity: QaSeverity::Error,
            message: "Translation is empty (will fall back to English).".to_string(),
        });
        return issues;
    }

    let en_ph = extract_placeholders(en);
    let vi_ph = extract_placeholders(vi);
    if en_ph != vi_ph {
        issues.push(QaIssue {
            severity: QaSeverity::Error,
            message: format!("Placeholder mismatch: expected {en_ph:?}, got {vi_ph:?}"),
        });
    }

    if vi.contains('\u{2013}') || vi.contains('\u{2014}') {
        issues.push(QaIssue {
            severity: QaSeverity::Warning,
            message: "Contains en/em dash (- recommended).".to_string(),
        });
    }

    let en_len = en.chars().count();
    let vi_len = vi.chars().count();
    if en_len > 0 && en_len <= 24 && vi_len as f32 > (en_len as f32 * 2.2) && vi_len >= 18 {
        issues.push(QaIssue {
            severity: QaSeverity::Warning,
            message: format!("Longer than source ({vi_len} vs {en_len} chars) - check button fit."),
        });
    }

    if en == vi && en_len > 14 && !en.starts_with("http") {
        issues.push(QaIssue {
            severity: QaSeverity::Info,
            message: "Identical to English source.".to_string(),
        });
    }

    issues
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn detects_placeholder_mismatch_and_dashes_in_qa() {
        let issues = check_translation_qa("Hello {name} ({count})", "Xin chào {ten} – OK");
        assert!(
            issues
                .iter()
                .any(|i| i.severity == QaSeverity::Error
                    && i.message.contains("Placeholder mismatch"))
        );
        assert!(issues
            .iter()
            .any(|i| i.severity == QaSeverity::Warning && i.message.contains("en/em dash")));

        assert!(check_translation_qa("Hello {name}", "Xin chào {name}").is_empty());
    }

    #[test]
    fn preserves_exact_key_order_and_persists_review_sidecar() {
        let dir = tempdir().unwrap();
        fs::write(
            dir.path().join("en-US.json"),
            r#"{"meta":{"locale":"en-US","name":"English","version":1},"translations":{"z.last":"Last","a.first":"First"}}"#,
        )
        .unwrap();
        fs::write(
            dir.path().join("vi-VN.json"),
            r#"{"meta":{"locale":"vi-VN","name":"Tiếng Việt","version":1},"translations":{"a.first":"Đầu tiên","z.last":"Cuối cùng"}}"#,
        )
        .unwrap();

        let mut store = TranslationStore::load(dir.path(), "vi-VN").unwrap();
        assert_eq!(store.rows[0].key, "z.last");
        assert_eq!(store.rows[1].key, "a.first");

        store.rows[0].vi = "Cuối cùng (đã sửa)".to_string();
        store.rows[0].status = ReviewStatus::Approved;
        store.rows[0].note = "OK".to_string();
        store.save_all().unwrap();

        let raw_vi = fs::read_to_string(dir.path().join("vi-VN.json")).unwrap();
        let z_pos = raw_vi.find("\"z.last\"").unwrap();
        let a_pos = raw_vi.find("\"a.first\"").unwrap();
        assert!(
            z_pos < a_pos,
            "serialized JSON must preserve en-US key order"
        );

        let reloaded = TranslationStore::load(dir.path(), "vi-VN").unwrap();
        assert_eq!(reloaded.rows[0].status, ReviewStatus::Approved);
        assert_eq!(reloaded.rows[0].note, "OK");
        assert_eq!(reloaded.rows[0].vi, "Cuối cùng (đã sửa)");
    }
}
