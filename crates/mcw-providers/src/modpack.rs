use crate::curseforge::CurseForgeClient;
use crate::{ProviderError, Result};
use mcw_models::instance::ModLoader;
use mcw_net::{DownloadClient, DownloadOutcome, DownloadRequest};
use mcw_storage::{atomic_write_json, ContentStore, InstanceStore, LauncherPaths};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use zip::ZipArchive;

fn adopt_downloaded_mods(paths: &LauncherPaths, outcomes: &[DownloadOutcome]) {
    for out in outcomes {
        if !out.skipped
            && fs::metadata(&out.destination)
                .map(|m| m.len() >= 64 * 1024)
                .unwrap_or(false)
        {
            let _ = ContentStore::adopt(paths, &out.destination);
        }
    }
}

pub type ModpackProgressCallback = Arc<dyn Fn(u64, u64, String) + Send + Sync>;

const DOWNLOAD_CONCURRENCY: usize = 20;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManualDownloadItem {
    pub mod_id: u64,
    pub file_id: u64,
    pub file_name: String,
    pub website_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModpackInstallReport {
    pub instance_id: String,
    pub game_version: String,
    pub loader: ModLoader,
    pub downloaded_files: usize,
    pub extracted_overrides: usize,
    pub manual_downloads: Vec<ManualDownloadItem>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct MrpackIndex {
    pub(crate) name: String,
    #[serde(rename = "versionId", default)]
    pub(crate) version_id: String,
    pub(crate) dependencies: HashMap<String, String>,
    #[serde(default)]
    pub(crate) files: Vec<MrpackFile>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct MrpackFile {
    pub(crate) path: String,
    #[serde(default)]
    pub(crate) hashes: HashMap<String, String>,
    #[serde(default)]
    pub(crate) downloads: Vec<String>,
    #[serde(rename = "fileSize", default)]
    pub(crate) file_size: u64,
    #[serde(default)]
    pub(crate) env: Option<HashMap<String, String>>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct CurseForgeManifest {
    pub(crate) name: String,
    pub(crate) minecraft: CfMinecraftSpec,
    #[serde(default)]
    pub(crate) overrides: Option<String>,
    #[serde(default)]
    pub(crate) files: Vec<CfManifestFile>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct CfMinecraftSpec {
    pub(crate) version: String,
    #[serde(rename = "modLoaders", default)]
    pub(crate) mod_loaders: Vec<CfModLoader>,
    #[serde(rename = "modLoader", default)]
    pub(crate) mod_loader: Option<CfModLoader>,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct CfModLoader {
    pub(crate) id: String,
    #[serde(default)]
    pub(crate) primary: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModpackOptionalFile {
    pub id: String,
    pub name: String,
    pub path: String,
    pub default_selected: bool,
}

#[derive(Debug, Clone)]
pub struct ModpackInstallOptions {
    pub include_optional: bool,
    pub selected_optional_paths: Option<HashSet<String>>,
}

impl Default for ModpackInstallOptions {
    fn default() -> Self {
        Self {
            include_optional: true,
            selected_optional_paths: None,
        }
    }
}

impl ModpackInstallOptions {
    pub fn should_include(&self, key: &str) -> bool {
        if !self.include_optional {
            return false;
        }
        match self.selected_optional_paths {
            Some(ref set) => set.contains(key),
            None => true,
        }
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct CfManifestFile {
    #[serde(rename = "projectID")]
    pub(crate) project_id: u64,
    #[serde(rename = "fileID")]
    pub(crate) file_id: u64,
    #[serde(default = "default_true")]
    pub(crate) required: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModpackExportMode {
    /// Modrinth `.mrpack` format (`modrinth.index.json` + `overrides/`).
    Mrpack,
    /// Lightweight provider profile `.zip` (`manifest.json` + `mcw_profile.json` + `overrides/config`).
    ProviderProfile,
    /// MCW Portable package `.mcwpack` (`mcw_package.json` + instance settings + mods/configs/packs).
    Portable { full: bool },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportTreeEntry {
    pub rel_path: String,
    pub parent_dir: Option<String>,
    pub is_dir: bool,
    pub file_count: usize,
    pub size_bytes: u64,
    pub default_included: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModpackExportOptions {
    pub mode: ModpackExportMode,
    pub include_saves: bool,
    pub disable_mod_repair_and_updates: bool,
    #[serde(default = "default_true_opt")]
    pub disable_launch_checking: bool,
    #[serde(default)]
    pub excluded_paths: Vec<String>,
    #[serde(default)]
    pub extra_included_paths: Vec<String>,
}

fn default_true_opt() -> bool {
    true
}

impl Default for ModpackExportOptions {
    fn default() -> Self {
        Self {
            mode: ModpackExportMode::Mrpack,
            include_saves: false,
            disable_mod_repair_and_updates: true,
            disable_launch_checking: true,
            excluded_paths: Vec::new(),
            extra_included_paths: Vec::new(),
        }
    }
}

/// Keeps exact source modpack names untouched whenever they already fit cleanly (`<= max_len`),
/// and applies smart shortening (removing invalid Windows characters, bracketed tags, and
/// trailing loader/version suffixes on word boundaries) only when the raw name is too long.
pub fn suggest_short_instance_name(raw_name: &str, max_len: usize) -> String {
    let sanitize_win = |s: &str| -> String {
        let mut out = String::with_capacity(s.len());
        let mut prev_space = false;
        for ch in s.chars() {
            if ch.is_control() || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
            {
                if !prev_space && !out.is_empty() {
                    out.push(' ');
                    prev_space = true;
                }
                continue;
            }
            if ch.is_whitespace() {
                if !prev_space && !out.is_empty() {
                    out.push(' ');
                    prev_space = true;
                }
            } else {
                out.push(ch);
                prev_space = false;
            }
        }
        out.trim_matches(|c: char| c == ' ' || c == '.').to_string()
    };

    let clean_exact = sanitize_win(raw_name);
    if clean_exact.is_empty() {
        return "Modpack".to_string();
    }
    if max_len == 0 || clean_exact.chars().count() <= max_len {
        return clean_exact;
    }

    // Strip [...] and (...) tags when shortening long names
    let mut stripped = String::with_capacity(clean_exact.len());
    let mut sq_depth = 0usize;
    let mut paren_depth = 0usize;
    for ch in clean_exact.chars() {
        match ch {
            '[' => sq_depth += 1,
            ']' => sq_depth = sq_depth.saturating_sub(1),
            '(' => paren_depth += 1,
            ')' => paren_depth = paren_depth.saturating_sub(1),
            _ if sq_depth == 0 && paren_depth == 0 => stripped.push(ch),
            _ => {}
        }
    }
    let mut candidate = sanitize_win(&stripped);
    if candidate.is_empty() {
        candidate = clean_exact.clone();
    }

    // Drop common trailing edition/loader tags if still too long
    for suffix in [
        " - forge",
        " - fabric",
        " - neoforge",
        " - quilt",
        " forge",
        " fabric",
        " neoforge",
        " quilt",
        " release",
        " modpack",
    ] {
        if candidate.chars().count() <= max_len {
            break;
        }
        let lower = candidate.to_ascii_lowercase();
        if lower.ends_with(suffix) && candidate.len() > suffix.len() {
            let cut = candidate.len() - suffix.len();
            if candidate.is_char_boundary(cut) {
                candidate = sanitize_win(&candidate[..cut]);
            }
        }
    }

    if candidate.chars().count() <= max_len && !candidate.is_empty() {
        return candidate;
    }

    // Truncate cleanly along word boundaries
    let mut truncated = String::new();
    for word in candidate.split_whitespace() {
        let next_len = if truncated.is_empty() {
            word.chars().count()
        } else {
            truncated.chars().count() + 1 + word.chars().count()
        };
        if next_len > max_len {
            break;
        }
        if !truncated.is_empty() {
            truncated.push(' ');
        }
        truncated.push_str(word);
    }
    if truncated.is_empty() {
        truncated = candidate.chars().take(max_len).collect();
    }
    let final_clean = truncated
        .trim_matches(|c: char| c == ' ' || c == '.' || c == '-' || c == ':')
        .to_string();
    if final_clean.is_empty() {
        "Modpack".to_string()
    } else {
        final_clean
    }
}

/// Inspects a local `.mrpack`, CurseForge `.zip`, or `.mcwpack` archive and returns its
/// exact source name (or shortened fallback when exceeding 36 characters).
pub fn inspect_archive_name(archive_path: &Path) -> Option<String> {
    if !archive_path.is_file() {
        return None;
    }
    let file = File::open(archive_path).ok()?;
    let mut archive = ZipArchive::new(file).ok()?;

    if let Ok(entry) = archive.by_name("modrinth.index.json") {
        if let Ok(idx) = serde_json::from_reader::<_, MrpackIndex>(entry) {
            if !idx.name.trim().is_empty() {
                return Some(suggest_short_instance_name(&idx.name, 36));
            }
        }
    }
    if let Ok(entry) = archive.by_name("manifest.json") {
        if let Ok(manifest) = serde_json::from_reader::<_, CurseForgeManifest>(entry) {
            if !manifest.name.trim().is_empty() {
                return Some(suggest_short_instance_name(&manifest.name, 36));
            }
        }
    }
    if let Ok(entry) = archive.by_name("mcw_package.json") {
        if let Ok(pkg_val) = serde_json::from_reader::<_, serde_json::Value>(entry) {
            if let Some(name) = pkg_val
                .get("instance")
                .and_then(|i| i.get("name"))
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                return Some(suggest_short_instance_name(name, 36));
            }
        }
    }
    if let Some(prefix) = find_prism_prefix(&mut archive) {
        let cfg_name = format!("{prefix}instance.cfg");
        if let Ok(mut entry) = archive.by_name(&cfg_name) {
            let mut raw_cfg = String::new();
            if io::Read::read_to_string(&mut entry, &mut raw_cfg).is_ok() {
                if let Some(name) = parse_prism_instance_cfg(&raw_cfg).name {
                    if !name.trim().is_empty() {
                        return Some(suggest_short_instance_name(&name, 36));
                    }
                }
            }
        }
        let folder_name = prefix.trim_end_matches('/');
        if !folder_name.is_empty() {
            return Some(suggest_short_instance_name(folder_name, 36));
        }
    }
    archive_path
        .file_stem()
        .and_then(|s| s.to_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| suggest_short_instance_name(s, 36))
}

pub struct ModpackInstaller;

impl ModpackInstaller {
    /// Inspects a local `.mrpack` or CurseForge `.zip` archive and returns any optional files
    /// that the user can toggle before installation.
    pub fn inspect_optional_files(archive_path: &Path) -> Result<Vec<ModpackOptionalFile>> {
        let file = File::open(archive_path)?;
        let mut archive = ZipArchive::new(file)
            .map_err(|e| ProviderError::Io(io::Error::other(format!("Invalid archive: {e}"))))?;

        if let Ok(entry) = archive.by_name("modrinth.index.json") {
            let index: MrpackIndex = serde_json::from_reader(entry)?;
            let mut out = Vec::new();
            for f in index.files {
                let is_optional = f
                    .env
                    .as_ref()
                    .and_then(|e| e.get("client"))
                    .is_some_and(|v| v.eq_ignore_ascii_case("optional"));
                if is_optional {
                    let name = Path::new(&f.path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(&f.path)
                        .to_string();
                    out.push(ModpackOptionalFile {
                        id: f.path.clone(),
                        name,
                        path: f.path,
                        default_selected: true,
                    });
                }
            }
            return Ok(out);
        }

        if let Ok(entry) = archive.by_name("manifest.json") {
            let manifest: CurseForgeManifest = serde_json::from_reader(entry)?;
            let mut out = Vec::new();
            for f in manifest.files {
                if !f.required {
                    let key = format!("{}:{}", f.project_id, f.file_id);
                    out.push(ModpackOptionalFile {
                        id: key.clone(),
                        name: format!("CurseForge Project #{} (File #{})", f.project_id, f.file_id),
                        path: key,
                        default_selected: true,
                    });
                }
            }
            return Ok(out);
        }

        Ok(Vec::new())
    }

    /// Auto-detect and install either a Modrinth `.mrpack` or CurseForge `.zip` modpack.
    pub async fn install_from_archive(
        paths: &LauncherPaths,
        archive_path: &Path,
        instance_name_override: Option<&str>,
        downloader: &DownloadClient,
        curseforge: Option<&CurseForgeClient>,
    ) -> Result<ModpackInstallReport> {
        Self::install_from_archive_with_options(
            paths,
            archive_path,
            instance_name_override,
            downloader,
            curseforge,
            &ModpackInstallOptions::default(),
            None,
        )
        .await
    }

    pub async fn install_from_archive_with_progress(
        paths: &LauncherPaths,
        archive_path: &Path,
        instance_name_override: Option<&str>,
        downloader: &DownloadClient,
        curseforge: Option<&CurseForgeClient>,
        on_progress: Option<ModpackProgressCallback>,
    ) -> Result<ModpackInstallReport> {
        Self::install_from_archive_with_options(
            paths,
            archive_path,
            instance_name_override,
            downloader,
            curseforge,
            &ModpackInstallOptions::default(),
            on_progress,
        )
        .await
    }

    pub async fn install_from_archive_with_options(
        paths: &LauncherPaths,
        archive_path: &Path,
        instance_name_override: Option<&str>,
        downloader: &DownloadClient,
        curseforge: Option<&CurseForgeClient>,
        options: &ModpackInstallOptions,
        on_progress: Option<ModpackProgressCallback>,
    ) -> Result<ModpackInstallReport> {
        let file = File::open(archive_path)?;
        let mut archive = ZipArchive::new(file)
            .map_err(|e| ProviderError::Io(io::Error::other(format!("Invalid archive: {e}"))))?;

        if archive.by_name("mcw_package.json").is_ok() {
            drop(archive);
            return Self::install_mcwpack(paths, archive_path, instance_name_override, on_progress);
        }
        if archive.by_name("modrinth.index.json").is_ok() {
            drop(archive);
            return Self::install_mrpack(
                paths,
                archive_path,
                instance_name_override,
                downloader,
                options,
                on_progress,
            )
            .await;
        }
        if archive.by_name("manifest.json").is_ok() {
            drop(archive);
            return Self::install_curseforge_zip(
                paths,
                archive_path,
                instance_name_override,
                downloader,
                curseforge,
                options,
                on_progress,
            )
            .await;
        }
        if let Some(prism_prefix) = find_prism_prefix(&mut archive) {
            drop(archive);
            return Self::install_prism_zip(
                paths,
                archive_path,
                &prism_prefix,
                instance_name_override,
                on_progress,
            );
        }

        Err(ProviderError::Io(io::Error::other(
            "Unsupported modpack archive: missing mcw_package.json, modrinth.index.json, manifest.json, or Prism/MultiMC mmc-pack.json",
        )))
    }

    fn install_mcwpack(
        paths: &LauncherPaths,
        archive_path: &Path,
        name_override: Option<&str>,
        on_progress: Option<ModpackProgressCallback>,
    ) -> Result<ModpackInstallReport> {
        let pkg_val: serde_json::Value = {
            let file = File::open(archive_path)?;
            let mut archive = ZipArchive::new(file)
                .map_err(|e| ProviderError::Io(io::Error::other(e.to_string())))?;
            let entry = archive
                .by_name("mcw_package.json")
                .map_err(|e| ProviderError::Io(io::Error::other(e.to_string())))?;
            serde_json::from_reader(entry)?
        };

        let inst_meta: mcw_models::instance::Instance = pkg_val
            .get("instance")
            .cloned()
            .ok_or_else(|| {
                ProviderError::Io(io::Error::other("mcw_package.json is missing 'instance'"))
            })
            .and_then(|v| serde_json::from_value(v).map_err(ProviderError::from))?;
        let pkg_settings: Option<mcw_models::instance::InstanceSettings> = pkg_val
            .get("settings")
            .cloned()
            .and_then(|v| serde_json::from_value(v).ok());

        let raw_base = match name_override.map(str::trim).filter(|s| !s.is_empty()) {
            Some(explicit) => explicit.to_string(),
            None => suggest_short_instance_name(&inst_meta.name, 36),
        };
        let store = InstanceStore::new(paths);
        let target_name = store
            .resolve_unique_instance_name(&raw_base)
            .map_err(|e| ProviderError::Io(io::Error::other(e.to_string())))?;

        let disable_flag = pkg_val
            .get("disable_mod_repair_and_updates")
            .and_then(|v| v.as_bool())
            .or_else(|| {
                pkg_settings
                    .as_ref()
                    .and_then(|s| s.disable_mod_repair_and_updates)
            })
            .unwrap_or(true);
        let disable_launch_checking = pkg_val
            .get("disable_launch_checking")
            .and_then(|v| v.as_bool())
            .or_else(|| {
                pkg_settings
                    .as_ref()
                    .and_then(|s| s.disable_launch_checking)
            })
            .unwrap_or(true);

        let loader = normalize_modloader(
            &inst_meta.mod_loader.name,
            &inst_meta.mod_loader.version,
            &inst_meta.version_id,
        );
        let (inst, mut inst_settings) = store
            .create_instance(&target_name, &inst_meta.version_id, loader.clone())
            .map_err(|e| ProviderError::Io(io::Error::other(e.to_string())))?;
        if let Some(mut settings) = pkg_settings {
            settings.disable_mod_repair_and_updates = Some(disable_flag);
            settings.disable_launch_checking = Some(disable_launch_checking);
            let _ = store.save_settings(&inst.instance_id, &settings);
        } else {
            inst_settings.disable_mod_repair_and_updates = Some(disable_flag);
            inst_settings.disable_launch_checking = Some(disable_launch_checking);
            let _ = store.save_settings(&inst.instance_id, &inst_settings);
        }

        let _ = atomic_write_json(
            &paths
                .instance_dir(&inst.instance_id)
                .join(".mcw")
                .join("mcwpack.json"),
            &serde_json::json!({
                "source": "mcwpack",
                "disable_mod_repair_and_updates": disable_flag,
                "disable_launch_checking": disable_launch_checking,
            }),
        );

        let mc_dir = paths.minecraft_dir(&inst.instance_id);
        if let Some(ref cb) = on_progress {
            cb(0, 1, "Extracting .mcwpack portable package...".to_string());
        }
        let extracted_overrides =
            extract_overrides(archive_path, &["overrides/", ".minecraft/"], &mc_dir)?;
        extract_embedded_instance_icon(archive_path, &store, &inst.instance_id);

        Ok(ModpackInstallReport {
            instance_id: inst.instance_id,
            game_version: inst_meta.version_id,
            loader,
            downloaded_files: 0,
            extracted_overrides,
            manual_downloads: Vec::new(),
        })
    }

    fn install_prism_zip(
        paths: &LauncherPaths,
        archive_path: &Path,
        prefix: &str,
        name_override: Option<&str>,
        on_progress: Option<ModpackProgressCallback>,
    ) -> Result<ModpackInstallReport> {
        if let Some(ref cb) = on_progress {
            cb(
                0,
                1,
                "Reading Prism/MultiMC instance metadata...".to_string(),
            );
        }

        struct PrismZipMetadata {
            pack_json: Option<serde_json::Value>,
            pack_raw: Option<Vec<u8>>,
            patch_uids: HashSet<String>,
            cfg_parsed: PrismInstanceCfg,
            icon_bytes: Option<Vec<u8>>,
        }
        let PrismZipMetadata {
            pack_json,
            pack_raw,
            patch_uids,
            cfg_parsed,
            icon_bytes,
        } = {
            let file = File::open(archive_path)?;
            let mut archive = ZipArchive::new(file)
                .map_err(|e| ProviderError::Io(io::Error::other(e.to_string())))?;

            let pack_name = format!("{prefix}mmc-pack.json");
            let (pack_json, pack_raw) = match archive.by_name(&pack_name) {
                Ok(mut entry) => {
                    let mut buf = Vec::new();
                    let _ = io::Read::read_to_end(&mut entry, &mut buf);
                    let parsed = serde_json::from_slice(&buf).ok();
                    let raw = (!buf.is_empty()).then_some(buf);
                    (parsed, raw)
                }
                Err(_) => (None, None),
            };

            let patch_prefix = format!("{prefix}patches/");
            let mut patch_uids = HashSet::new();
            for raw_name in archive.file_names() {
                let norm = raw_name.replace('\\', "/");
                if let Some(rel) = norm.strip_prefix(&patch_prefix) {
                    if let Some(stem) = rel.strip_suffix(".json") {
                        if !stem.is_empty() && !stem.contains('/') {
                            patch_uids.insert(stem.to_ascii_lowercase());
                        }
                    }
                }
            }

            let cfg_name = format!("{prefix}instance.cfg");
            let cfg_parsed = match archive.by_name(&cfg_name) {
                Ok(mut entry) => {
                    let mut raw = String::new();
                    let _ = io::Read::read_to_string(&mut entry, &mut raw);
                    parse_prism_instance_cfg(&raw)
                }
                Err(_) => PrismInstanceCfg::default(),
            };

            let mut icon_bytes = None;
            let mut icon_candidates: Vec<String> = Vec::new();
            if let Some(ref key) = cfg_parsed.icon_key {
                let clean = key.trim();
                if !clean.is_empty()
                    && !clean.contains(['/', '\\', ':'])
                    && clean != "."
                    && clean != ".."
                {
                    for ext in ["png", "jpg", "jpeg", "webp", "ico"] {
                        icon_candidates.push(format!("{prefix}{clean}.{ext}"));
                    }
                    icon_candidates.push(format!("{prefix}{clean}"));
                }
            }
            icon_candidates.push(format!("{prefix}icon.png"));
            icon_candidates.push(format!("{prefix}.minecraft/icon.png"));
            icon_candidates.push(format!("{prefix}minecraft/icon.png"));
            for icon_rel in icon_candidates {
                if let Ok(mut entry) = archive.by_name(&icon_rel) {
                    let mut buf = Vec::new();
                    if io::Read::read_to_end(&mut entry, &mut buf).is_ok() && !buf.is_empty() {
                        icon_bytes = Some(buf);
                        break;
                    }
                }
            }

            PrismZipMetadata {
                pack_json,
                pack_raw,
                patch_uids,
                cfg_parsed,
                icon_bytes,
            }
        };

        let mut game_version = cfg_parsed
            .intended_version
            .clone()
            .unwrap_or_else(|| "1.20.1".to_string());
        let mut loader = ModLoader::vanilla();
        if let Some(ref pj) = pack_json {
            if let Some(components) = pj.get("components").and_then(|v| v.as_array()) {
                let mut has_babric = false;
                let mut has_ornithe = false;
                let mut has_legacyfabric = false;
                for comp in components {
                    if comp
                        .get("disabled")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false)
                    {
                        continue;
                    }
                    let uid = comp.get("uid").and_then(|v| v.as_str()).unwrap_or("");
                    let uid_low = uid.to_ascii_lowercase();
                    if uid_low.contains("babric") {
                        has_babric = true;
                    }
                    if uid_low.contains("ornithe") {
                        has_ornithe = true;
                    }
                    if uid_low.contains("legacyfabric") {
                        has_legacyfabric = true;
                    }
                    let ver = comp
                        .get("version")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .trim();
                    if uid == "net.minecraft" && !ver.is_empty() {
                        game_version = ver.to_string();
                    }
                }
                for comp in components {
                    if comp
                        .get("disabled")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false)
                    {
                        continue;
                    }
                    let uid = comp.get("uid").and_then(|v| v.as_str()).unwrap_or("");
                    let uid_low = uid.to_ascii_lowercase();
                    let ver = comp
                        .get("version")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .trim();
                    let mapped = match uid {
                        "net.fabricmc.fabric-loader" => {
                            if has_babric {
                                Some("babric")
                            } else if has_ornithe {
                                Some("ornithe")
                            } else if has_legacyfabric {
                                Some("legacyfabric")
                            } else {
                                Some("fabric")
                            }
                        }
                        "org.quiltmc.quilt-loader" => Some("quilt"),
                        "net.neoforged" => Some("neoforge"),
                        "net.minecraftforge" => Some("forge"),
                        _ if uid_low.contains("babric")
                            && (uid_low.contains("loader") || uid_low == "babric") =>
                        {
                            Some("babric")
                        }
                        _ if uid_low.contains("ornithe") && uid_low.contains("loader") => {
                            Some("ornithe")
                        }
                        _ if uid_low.contains("legacyfabric") && uid_low.contains("loader") => {
                            Some("legacyfabric")
                        }
                        _ => None,
                    };
                    if let Some(kind) = mapped {
                        // If the archive ships a local patch file for this loader UID, keep Vanilla so
                        // OneSixPatch applies the bundled patch directly without querying remote Meta.
                        if patch_uids.contains(&uid_low) {
                            loader = ModLoader::vanilla();
                        } else {
                            loader = normalize_modloader(kind, ver, &game_version);
                        }
                        break;
                    }
                }
            }
        }

        let fallback_name = cfg_parsed
            .name
            .clone()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| {
                let f = prefix.trim_end_matches('/');
                if !f.is_empty() {
                    Some(f.to_string())
                } else {
                    None
                }
            })
            .or_else(|| {
                archive_path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .map(str::to_string)
            })
            .unwrap_or_else(|| "Prism Instance".to_string());
        let raw_base = match name_override.map(str::trim).filter(|s| !s.is_empty()) {
            Some(explicit) => explicit.to_string(),
            None => suggest_short_instance_name(&fallback_name, 36),
        };

        let store = InstanceStore::new(paths);
        let target_name = store
            .resolve_unique_instance_name(&raw_base)
            .map_err(|e| ProviderError::Io(io::Error::other(e.to_string())))?;
        let (inst, mut inst_settings) = store
            .create_instance(&target_name, &game_version, loader.clone())
            .map_err(|e| ProviderError::Io(io::Error::other(e.to_string())))?;

        if let Some(min_mb) = cfg_parsed.min_mem_mb {
            if min_mb >= 256 {
                inst_settings.min_memory = min_mb;
            }
        }
        if let Some(max_mb) = cfg_parsed.max_mem_mb {
            if max_mb >= 512 {
                inst_settings.max_memory = max_mb.max(inst_settings.min_memory);
            }
        }
        if !cfg_parsed.jvm_args.is_empty() {
            inst_settings.jvm_arguments = cfg_parsed.jvm_args;
        }
        let _ = store.save_settings(&inst.instance_id, &inst_settings);

        if let Some(notes) = cfg_parsed.notes.filter(|n| !n.trim().is_empty()) {
            let _ = fs::write(
                paths.instance_dir(&inst.instance_id).join("notes.txt"),
                notes,
            );
        }
        if let Some(bytes) = icon_bytes {
            let _ =
                store.set_instance_icon_bytes_with_origin(&inst.instance_id, &bytes, "embedded");
        }

        let inst_dir = paths.instance_dir(&inst.instance_id);
        let mc_dir = paths.minecraft_dir(&inst.instance_id);
        fs::create_dir_all(&mc_dir)?;
        if let Some(ref cb) = on_progress {
            cb(
                0,
                1,
                "Extracting Prism/MultiMC instance files...".to_string(),
            );
        }
        if let Some(raw_pack) = pack_raw {
            let _ = fs::write(inst_dir.join("mmc-pack.json"), raw_pack);
        }
        let p_patches = format!("{prefix}patches/");
        let p_jarmods = format!("{prefix}jarmods/");
        let p_libs = format!("{prefix}libraries/");
        let extracted_patches =
            extract_overrides(archive_path, &[&p_patches], &inst_dir.join("patches"))?;
        let extracted_jarmods =
            extract_overrides(archive_path, &[&p_jarmods], &inst_dir.join("jarmods"))?;
        let extracted_libs =
            extract_overrides(archive_path, &[&p_libs], &inst_dir.join("libraries"))?;
        if extracted_patches > 0 || extracted_jarmods > 0 {
            inst_settings.disable_mod_repair_and_updates = Some(true);
            inst_settings.disable_launch_checking = Some(true);
            let _ = store.save_settings(&inst.instance_id, &inst_settings);
        }

        let p_dot = format!("{prefix}.minecraft/");
        let p_plain = format!("{prefix}minecraft/");
        let extracted = extract_overrides(archive_path, &[&p_dot, &p_plain], &mc_dir)?
            + extracted_patches
            + extracted_jarmods
            + extracted_libs;
        if let Some(ref cb) = on_progress {
            cb(1, 1, "Prism/MultiMC instance imported.".to_string());
        }

        Ok(ModpackInstallReport {
            instance_id: inst.instance_id,
            game_version,
            loader,
            downloaded_files: 0,
            extracted_overrides: extracted,
            manual_downloads: Vec::new(),
        })
    }

    async fn install_mrpack(
        paths: &LauncherPaths,
        archive_path: &Path,
        name_override: Option<&str>,
        downloader: &DownloadClient,
        options: &ModpackInstallOptions,
        on_progress: Option<ModpackProgressCallback>,
    ) -> Result<ModpackInstallReport> {
        let index: MrpackIndex = {
            let file = File::open(archive_path)?;
            let mut archive = ZipArchive::new(file)
                .map_err(|e| ProviderError::Io(io::Error::other(e.to_string())))?;
            let entry = archive
                .by_name("modrinth.index.json")
                .map_err(|e| ProviderError::Io(io::Error::other(e.to_string())))?;
            serde_json::from_reader(entry)?
        };

        let game_version = index
            .dependencies
            .get("minecraft")
            .cloned()
            .unwrap_or_else(|| "1.21.4".to_string());
        let loader = parse_mrpack_loader(&index.dependencies, &game_version);
        let base_name = match name_override.map(str::trim).filter(|s| !s.is_empty()) {
            Some(explicit) => explicit.to_string(),
            None => suggest_short_instance_name(&index.name, 36),
        };

        let store = InstanceStore::new(paths);
        let target_name = store
            .resolve_unique_instance_name(&base_name)
            .map_err(|e| ProviderError::Io(io::Error::other(e.to_string())))?;
        let (inst, mut inst_settings) = store
            .create_instance(&target_name, &game_version, loader.clone())
            .map_err(|e| ProviderError::Io(io::Error::other(e.to_string())))?;
        inst_settings.disable_mod_repair_and_updates = Some(true);
        inst_settings.disable_launch_checking = Some(true);
        let _ = store.save_settings(&inst.instance_id, &inst_settings);
        let mc_dir = paths.minecraft_dir(&inst.instance_id);

        let mut requests = Vec::new();
        let mut managed_files = Vec::new();
        let mut hardlinked_files = 0usize;
        for f in &index.files {
            if let Some(ref env) = f.env {
                if env
                    .get("client")
                    .map(|v| v.eq_ignore_ascii_case("unsupported"))
                    .unwrap_or(false)
                {
                    continue;
                }
                if env
                    .get("client")
                    .map(|v| v.eq_ignore_ascii_case("optional"))
                    .unwrap_or(false)
                    && !options.should_include(&f.path)
                {
                    continue;
                }
            }
            managed_files.push(f.path.replace('\\', "/"));
            let dest = safe_join_under(&mc_dir, &f.path)?;
            if let Some(sha256) = f.hashes.get("sha256") {
                if ContentStore::try_hardlink_from_store(paths, sha256, &dest).is_some() {
                    hardlinked_files += 1;
                    continue;
                }
            }
            let Some(primary_url) = f.downloads.first() else {
                continue;
            };
            let mut req = DownloadRequest::new(primary_url, dest)
                .with_sha1(f.hashes.get("sha1").cloned())
                .with_size(f.file_size);
            if f.downloads.len() > 1 {
                req.mirrors = f.downloads[1..].to_vec();
            }
            requests.push(req);
        }

        let downloaded_files = requests.len() + hardlinked_files;
        let prog_cb = on_progress.clone();
        let outcomes = downloader
            .download_batch(requests, DOWNLOAD_CONCURRENCY, move |done, tot| {
                if let Some(ref cb) = prog_cb {
                    cb(done, tot, format!("Downloading mods {done}/{tot}..."));
                }
            })
            .await?;

        if let Some(ref cb) = on_progress {
            cb(1, 1, "Extracting overrides...".to_string());
        }
        let paths_bg = paths.clone();
        let archive_bg = archive_path.to_path_buf();
        let mc_dir_bg = mc_dir.clone();
        let inst_id_bg = inst.instance_id.clone();
        let extracted_overrides = tokio::task::spawn_blocking(move || -> Result<usize> {
            adopt_downloaded_mods(&paths_bg, &outcomes);
            let extracted = extract_overrides(
                &archive_bg,
                &["overrides/", "client-overrides/"],
                &mc_dir_bg,
            )?;
            let store_bg = InstanceStore::new(&paths_bg);
            extract_embedded_instance_icon(&archive_bg, &store_bg, &inst_id_bg);
            Ok(extracted)
        })
        .await
        .map_err(|e| ProviderError::Io(io::Error::other(e.to_string())))??;
        let _ = crate::pack_registry::ModrinthPackRegistry::save(
            &paths.instance_dir(&inst.instance_id),
            &crate::pack_registry::ModrinthPackRecord {
                source: "modrinth".to_string(),
                project_id: String::new(),
                project_slug: String::new(),
                version_id: String::new(),
                version_number: index.version_id.clone(),
                pack_name: target_name.to_string(),
                managed_files,
                updated_at: String::new(),
            },
        );

        Ok(ModpackInstallReport {
            instance_id: inst.instance_id,
            game_version,
            loader,
            downloaded_files,
            extracted_overrides,
            manual_downloads: Vec::new(),
        })
    }

    async fn install_curseforge_zip(
        paths: &LauncherPaths,
        archive_path: &Path,
        name_override: Option<&str>,
        downloader: &DownloadClient,
        curseforge: Option<&CurseForgeClient>,
        options: &ModpackInstallOptions,
        on_progress: Option<ModpackProgressCallback>,
    ) -> Result<ModpackInstallReport> {
        let manifest: CurseForgeManifest = {
            let file = File::open(archive_path)?;
            let mut archive = ZipArchive::new(file)
                .map_err(|e| ProviderError::Io(io::Error::other(e.to_string())))?;
            let entry = archive
                .by_name("manifest.json")
                .map_err(|e| ProviderError::Io(io::Error::other(e.to_string())))?;
            serde_json::from_reader(entry)?
        };

        let game_version = manifest.minecraft.version.clone();
        let mut cf_loaders = manifest.minecraft.mod_loaders.clone();
        if cf_loaders.is_empty() {
            if let Some(single) = manifest.minecraft.mod_loader.clone() {
                cf_loaders.push(single);
            }
        }
        let loader = parse_cf_loader(&cf_loaders, &game_version);
        let base_name = match name_override.map(str::trim).filter(|s| !s.is_empty()) {
            Some(explicit) => explicit.to_string(),
            None => suggest_short_instance_name(&manifest.name, 36),
        };

        let store = InstanceStore::new(paths);
        let target_name = store
            .resolve_unique_instance_name(&base_name)
            .map_err(|e| ProviderError::Io(io::Error::other(e.to_string())))?;
        let (inst, mut inst_settings) = store
            .create_instance(&target_name, &game_version, loader.clone())
            .map_err(|e| ProviderError::Io(io::Error::other(e.to_string())))?;
        inst_settings.disable_mod_repair_and_updates = Some(true);
        inst_settings.disable_launch_checking = Some(true);
        let _ = store.save_settings(&inst.instance_id, &inst_settings);
        let mc_dir = paths.minecraft_dir(&inst.instance_id);
        let mods_dir = mc_dir.join("mods");
        fs::create_dir_all(&mods_dir)?;

        let mut resolved = Vec::new();
        let mut mod_urls: HashMap<u64, String> = HashMap::new();
        let selected_cf_files: Vec<&CfManifestFile> = manifest
            .files
            .iter()
            .filter(|f| {
                f.required || options.should_include(&format!("{}:{}", f.project_id, f.file_id))
            })
            .collect();
        if !selected_cf_files.is_empty() {
            let cf_client = curseforge.ok_or(ProviderError::MissingApiKey)?;
            if let Some(ref cb) = on_progress {
                cb(
                    0,
                    selected_cf_files.len() as u64,
                    format!(
                        "Resolving {} CurseForge mod files...",
                        selected_cf_files.len()
                    ),
                );
            }
            let file_ids: Vec<u64> = selected_cf_files.iter().map(|f| f.file_id).collect();
            resolved = cf_client.get_files_batch(&file_ids).await?;

            // Batch-resolve project websiteUrl/slug for any files with third-party distribution disabled
            // so manual download links go directly to CurseForge's `/download/{file_id}` countdown page.
            let opt_out_mod_ids: Vec<u64> = resolved
                .iter()
                .filter(|f| {
                    f.download_url
                        .as_deref()
                        .map(str::trim)
                        .unwrap_or("")
                        .is_empty()
                })
                .map(|f| f.mod_id)
                .collect();
            if !opt_out_mod_ids.is_empty() {
                if let Ok(mods_meta) = cf_client.get_mods_batch(&opt_out_mod_ids).await {
                    for m in mods_meta {
                        let best = m
                            .links
                            .as_ref()
                            .and_then(|l| l.website_url.clone())
                            .filter(|u| !u.trim().is_empty())
                            .unwrap_or_else(|| m.slug.clone());
                        if !best.is_empty() {
                            mod_urls.insert(m.id, best);
                        }
                    }
                }
            }
        }

        let mut requests = Vec::new();
        let mut manual_downloads = Vec::new();
        let mut managed_files = Vec::new();
        for cf_file in resolved {
            let project_ref = mod_urls.get(&cf_file.mod_id).map(String::as_str);
            managed_files.push(format!("mods/{}", cf_file.file_name));
            match cf_file.require_download_url(project_ref) {
                Ok(url) => {
                    let dest = mods_dir.join(&cf_file.file_name);
                    requests.push(
                        DownloadRequest::new(url, dest)
                            .with_sha1(cf_file.sha1())
                            .with_size(cf_file.file_length),
                    );
                }
                Err(ProviderError::ManualDownloadRequired {
                    mod_id,
                    file_id,
                    file_name,
                    website_url,
                }) => {
                    manual_downloads.push(ManualDownloadItem {
                        mod_id,
                        file_id,
                        file_name,
                        website_url,
                    });
                }
                Err(other) => return Err(other),
            }
        }

        let downloaded_files = requests.len();
        let prog_cb = on_progress.clone();
        let outcomes = downloader
            .download_batch(requests, DOWNLOAD_CONCURRENCY, move |done, tot| {
                if let Some(ref cb) = prog_cb {
                    cb(done, tot, format!("Downloading mods {done}/{tot}..."));
                }
            })
            .await?;

        if let Some(ref cb) = on_progress {
            cb(1, 1, "Extracting overrides...".to_string());
        }
        let override_prefix = format!(
            "{}/",
            manifest
                .overrides
                .as_deref()
                .unwrap_or("overrides")
                .trim_matches('/')
        );
        let paths_bg = paths.clone();
        let archive_bg = archive_path.to_path_buf();
        let mc_dir_bg = mc_dir.clone();
        let inst_id_bg = inst.instance_id.clone();
        let extracted_overrides = tokio::task::spawn_blocking(move || -> Result<usize> {
            adopt_downloaded_mods(&paths_bg, &outcomes);
            let extracted = extract_overrides(&archive_bg, &[&override_prefix], &mc_dir_bg)?;
            let store_bg = InstanceStore::new(&paths_bg);
            extract_embedded_instance_icon(&archive_bg, &store_bg, &inst_id_bg);
            Ok(extracted)
        })
        .await
        .map_err(|e| ProviderError::Io(io::Error::other(e.to_string())))??;
        let _ = crate::pack_registry::CurseForgePackRegistry::save(
            &paths.instance_dir(&inst.instance_id),
            &crate::pack_registry::CurseForgePackRecord {
                source: "curseforge".to_string(),
                mod_id: 0,
                slug: String::new(),
                pack_name: target_name,
                file_id: 0,
                file_name: archive_path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_string(),
                managed_files,
                updated_at: String::new(),
            },
        );

        // Persist pending manual downloads inside the instance folder so the user can resume later.
        let pending_path = paths
            .instance_dir(&inst.instance_id)
            .join("pending_manual_downloads.json");
        if !manual_downloads.is_empty() {
            if let Ok(json) = serde_json::to_string_pretty(&manual_downloads) {
                let _ = mcw_storage::atomic_write_text(&pending_path, &json);
            }
        }

        Ok(ModpackInstallReport {
            instance_id: inst.instance_id,
            game_version,
            loader,
            downloaded_files,
            extracted_overrides,
            manual_downloads,
        })
    }

    /// Load persisted pending manual downloads for an instance, filtering out any files
    /// that are already present in `.minecraft/mods/`.
    pub fn load_pending_manual_downloads(
        paths: &LauncherPaths,
        instance_id: &str,
    ) -> Vec<ManualDownloadItem> {
        let pending_path = paths
            .instance_dir(instance_id)
            .join("pending_manual_downloads.json");
        let Ok(raw) = fs::read_to_string(&pending_path) else {
            return Vec::new();
        };
        let items: Vec<ManualDownloadItem> = serde_json::from_str(&raw).unwrap_or_default();
        let mods_dir = paths.minecraft_dir(instance_id).join("mods");
        let remaining: Vec<ManualDownloadItem> = items
            .into_iter()
            .filter(|item| !mods_dir.join(&item.file_name).is_file())
            .collect();
        if remaining.is_empty() {
            let _ = fs::remove_file(&pending_path);
        }
        remaining
    }

    /// Scan `downloads_dir` (e.g. user's Downloads folder) and the instance's `mods/` folder
    /// for any matching `ManualDownloadItem` filenames and copy them into `instances/<id>/.minecraft/mods/`.
    /// Ignores incomplete browser downloads (`.crdownload`, `.part`, `.tmp`, 0-byte files) and handles
    /// browser duplicate suffixes like `ModName (1).jar` or URL-decoded spaces.
    /// Returns `(resolved_count, remaining)`.
    pub fn scan_and_import_manual_downloads(
        paths: &LauncherPaths,
        instance_id: &str,
        items: &[ManualDownloadItem],
        downloads_dir: &Path,
    ) -> Result<(usize, Vec<ManualDownloadItem>)> {
        let mods_dir = paths.minecraft_dir(instance_id).join("mods");
        fs::create_dir_all(&mods_dir)?;

        // Collect completed files in downloads_dir once for flexible matching.
        let download_entries: Vec<(String, PathBuf)> = fs::read_dir(downloads_dir)
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                if !path.is_file() {
                    return None;
                }
                let meta = entry.metadata().ok()?;
                if meta.len() == 0 {
                    return None;
                }
                let name = entry.file_name().to_string_lossy().to_string();
                let lower = name.to_ascii_lowercase();
                if lower.ends_with(".crdownload")
                    || lower.ends_with(".part")
                    || lower.ends_with(".tmp")
                {
                    return None;
                }
                Some((name, path))
            })
            .collect();

        let mut resolved = 0usize;
        let mut remaining = Vec::new();

        for item in items {
            let target = mods_dir.join(&item.file_name);
            if target.is_file() && target.metadata().map(|m| m.len() > 0).unwrap_or(false) {
                resolved += 1;
                continue;
            }
            let exact = downloads_dir.join(&item.file_name);
            let matched_src =
                if exact.is_file() && exact.metadata().map(|m| m.len() > 0).unwrap_or(false) {
                    Some(exact)
                } else {
                    find_matching_download(&item.file_name, &download_entries)
                };

            if let Some(src) = matched_src {
                fs::copy(&src, &target)?;
                resolved += 1;
            } else {
                remaining.push(item.clone());
            }
        }

        let pending_path = paths
            .instance_dir(instance_id)
            .join("pending_manual_downloads.json");
        if remaining.is_empty() {
            let _ = fs::remove_file(&pending_path);
        } else if let Ok(json) = serde_json::to_string_pretty(&remaining) {
            let _ = mcw_storage::atomic_write_text(&pending_path, &json);
        }

        Ok((resolved, remaining))
    }

    /// Export an existing instance as a shareable Modrinth `.mrpack` archive containing
    /// `modrinth.index.json` and `overrides/` (`mods/`, `config/`, `resourcepacks/`,
    /// `shaderpacks/`, `options.txt`) — excluding personal `saves/`, `logs/`, and `screenshots/`.
    pub fn export_to_mrpack(
        paths: &LauncherPaths,
        instance_id: &str,
        output_path: &Path,
    ) -> Result<usize> {
        use std::io::Write;
        use zip::write::SimpleFileOptions;
        use zip::ZipWriter;

        let store = InstanceStore::new(paths);
        let inst = store
            .load_instance(instance_id)
            .map_err(|e| ProviderError::Io(io::Error::other(e.to_string())))?;

        let mut deps = serde_json::Map::new();
        deps.insert(
            "minecraft".to_string(),
            serde_json::Value::String(inst.version_id.clone()),
        );
        match inst.mod_loader.name.to_ascii_lowercase().as_str() {
            "fabric" => {
                deps.insert(
                    "fabric-loader".to_string(),
                    serde_json::Value::String(inst.mod_loader.version.clone()),
                );
            }
            "quilt" => {
                deps.insert(
                    "quilt-loader".to_string(),
                    serde_json::Value::String(inst.mod_loader.version.clone()),
                );
            }
            "forge" => {
                deps.insert(
                    "forge".to_string(),
                    serde_json::Value::String(inst.mod_loader.version.clone()),
                );
            }
            "neoforge" => {
                deps.insert(
                    "neoforge".to_string(),
                    serde_json::Value::String(inst.mod_loader.version.clone()),
                );
            }
            _ => {}
        }

        let index_json = serde_json::json!({
            "formatVersion": 1,
            "game": "minecraft",
            "versionId": "1.0.0",
            "name": inst.name,
            "summary": format!("Exported from MCW Launcher: Rust Edition (MC {})", inst.version_id),
            "files": [],
            "dependencies": deps,
        });

        if let Some(parent) = output_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let file = File::create(output_path)?;
        let mut zip = ZipWriter::new(io::BufWriter::with_capacity(256 * 1024, file));
        let opts =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

        zip.start_file("modrinth.index.json", opts)
            .map_err(|e| ProviderError::Io(io::Error::other(e.to_string())))?;
        zip.write_all(serde_json::to_string_pretty(&index_json)?.as_bytes())?;

        let mc_dir = paths.minecraft_dir(instance_id);
        let include_dirs = ["mods", "config", "resourcepacks", "shaderpacks"];
        let mut exported_files = 0usize;

        for sub in include_dirs {
            let dir = mc_dir.join(sub);
            if !dir.is_dir() {
                continue;
            }
            for entry in walkdir::WalkDir::new(&dir).into_iter().flatten() {
                if !entry.file_type().is_file() {
                    continue;
                }
                let Ok(rel) = entry.path().strip_prefix(&mc_dir) else {
                    continue;
                };
                let zip_path = format!("overrides/{}", rel.to_string_lossy().replace('\\', "/"));
                zip.start_file(&zip_path, opts)
                    .map_err(|e| ProviderError::Io(io::Error::other(e.to_string())))?;
                let mut src = File::open(entry.path())?;
                io::copy(&mut src, &mut zip)?;
                exported_files += 1;
            }
        }

        let options_txt = mc_dir.join("options.txt");
        if options_txt.is_file() {
            zip.start_file("overrides/options.txt", opts)
                .map_err(|e| ProviderError::Io(io::Error::other(e.to_string())))?;
            let mut src = File::open(&options_txt)?;
            io::copy(&mut src, &mut zip)?;
            exported_files += 1;
        }

        zip.finish()
            .map_err(|e| ProviderError::Io(io::Error::other(e.to_string())))?;
        Ok(exported_files)
    }

    /// Scans top-level and depth-1 entries inside `.minecraft/` for the Selective Export Tree UI.
    pub fn scan_export_candidates(
        paths: &LauncherPaths,
        instance_id: &str,
        mode: ModpackExportMode,
        include_saves: bool,
    ) -> Vec<ExportTreeEntry> {
        const SKIP_ROOTS: &[&str] = &[
            "logs",
            "crash-reports",
            ".fabric",
            ".mixin.out",
            "natives",
            "versions",
            "libraries",
            "assets",
            ".mcw_trash",
        ];

        let mc_dir = paths.minecraft_dir(instance_id);
        let Ok(read_root) = fs::read_dir(&mc_dir) else {
            return Vec::new();
        };

        let default_dirs = default_included_dirs_for_mode(mode, include_saves);
        let mut top_dirs: Vec<(String, PathBuf)> = Vec::new();
        let mut top_files: Vec<(String, u64)> = Vec::new();

        for entry in read_root.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if name.trim().is_empty()
                || SKIP_ROOTS
                    .iter()
                    .any(|s| s.eq_ignore_ascii_case(name.as_str()))
            {
                continue;
            }
            if path.is_dir() {
                top_dirs.push((name, path));
            } else if path.is_file() {
                let sz = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                top_files.push((name, sz));
            }
        }

        top_dirs.sort_by_key(|a| a.0.to_ascii_lowercase());
        top_files.sort_by_key(|a| a.0.to_ascii_lowercase());

        let mut out = Vec::new();
        for (dir_name, dir_path) in top_dirs {
            let def_inc = default_dirs
                .iter()
                .any(|d| d.eq_ignore_ascii_case(dir_name.as_str()));

            let mut total_files = 0usize;
            let mut total_bytes = 0u64;
            let mut child_rows = Vec::new();

            if let Ok(read_children) = fs::read_dir(&dir_path) {
                let mut child_entries: Vec<(String, PathBuf, bool, u64)> = read_children
                    .flatten()
                    .filter_map(|c| {
                        let n = c.file_name().to_string_lossy().to_string();
                        if n.trim().is_empty() {
                            return None;
                        }
                        let p = c.path();
                        let meta = c.metadata().ok();
                        let is_d = meta
                            .as_ref()
                            .map(|m| m.is_dir())
                            .unwrap_or_else(|| p.is_dir());
                        let fsize = if is_d {
                            0
                        } else {
                            meta.map(|m| m.len()).unwrap_or(0)
                        };
                        Some((n, p, is_d, fsize))
                    })
                    .collect();
                child_entries.sort_by(|a, b| {
                    b.2.cmp(&a.2)
                        .then_with(|| a.0.to_ascii_lowercase().cmp(&b.0.to_ascii_lowercase()))
                });
                for (idx, (child_name, child_path, is_dir, fsize)) in
                    child_entries.into_iter().enumerate()
                {
                    let (c_count, c_size) = if is_dir {
                        dir_tree_stats(&child_path)
                    } else {
                        (1, fsize)
                    };
                    total_files += c_count;
                    total_bytes = total_bytes.saturating_add(c_size);
                    if idx < 200 {
                        child_rows.push(ExportTreeEntry {
                            rel_path: format!("{dir_name}/{child_name}"),
                            parent_dir: Some(dir_name.clone()),
                            is_dir,
                            file_count: c_count,
                            size_bytes: c_size,
                            default_included: def_inc,
                        });
                    }
                }
            }

            out.push(ExportTreeEntry {
                rel_path: dir_name.clone(),
                parent_dir: None,
                is_dir: true,
                file_count: total_files,
                size_bytes: total_bytes,
                default_included: def_inc,
            });
            out.extend(child_rows);
        }

        for (file_name, size_bytes) in top_files {
            let def_inc = file_name.eq_ignore_ascii_case("options.txt");
            out.push(ExportTreeEntry {
                rel_path: file_name,
                parent_dir: None,
                is_dir: false,
                file_count: 1,
                size_bytes,
                default_included: def_inc,
            });
        }

        out
    }

    /// Exports an instance using one of MCW Launcher's 3 standard modes:
    /// 1. `Mrpack` (`.mrpack`): `modrinth.index.json` + `overrides/` (+ optional `saves/`)
    /// 2. `ProviderProfile` (`-MCW-Profile.zip`): CurseForge-compatible `manifest.json` + `mcw_profile.json` + `overrides/config`
    /// 3. `Portable` (`.mcwpack`): `mcw_package.json` + `instance.json` + `settings.json` + `overrides/` (Smart or Full + optional `saves/`)
    pub fn export_instance(
        paths: &LauncherPaths,
        instance_id: &str,
        output_path: &Path,
        options: &ModpackExportOptions,
    ) -> Result<usize> {
        use std::io::Write;
        use zip::write::SimpleFileOptions;
        use zip::ZipWriter;

        let store = InstanceStore::new(paths);
        let (inst, settings) = store
            .get_instance(instance_id)
            .map_err(|e| ProviderError::Io(io::Error::other(e.to_string())))?;

        if let Some(parent) = output_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let file = File::create(output_path)?;
        let mut zip = ZipWriter::new(io::BufWriter::with_capacity(256 * 1024, file));
        let zopts =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

        let mc_dir = paths.minecraft_dir(instance_id);
        let mut exported_files = 0usize;
        let mut zctx = ExportZipContext {
            mc_dir: &mc_dir,
            prefix: "overrides/",
            zopts,
            excluded_paths: &options.excluded_paths,
            written_zip_paths: HashSet::new(),
        };

        match options.mode {
            ModpackExportMode::Mrpack => {
                let mut deps = serde_json::Map::new();
                deps.insert(
                    "minecraft".to_string(),
                    serde_json::Value::String(inst.version_id.clone()),
                );
                let loader_key = match inst.mod_loader.name.to_ascii_lowercase().as_str() {
                    "fabric" => Some("fabric-loader"),
                    "quilt" => Some("quilt-loader"),
                    "forge" => Some("forge"),
                    "neoforge" => Some("neoforge"),
                    _ => None,
                };
                if let Some(k) = loader_key {
                    if !inst.mod_loader.version.is_empty() && inst.mod_loader.version != "-1" {
                        deps.insert(
                            k.to_string(),
                            serde_json::Value::String(inst.mod_loader.version.clone()),
                        );
                    }
                }
                let index_json = serde_json::json!({
                    "formatVersion": 1,
                    "game": "minecraft",
                    "versionId": "1.0.0",
                    "name": inst.name,
                    "summary": format!("Exported from MCW Launcher: Rust Edition ({})", inst.version_id),
                    "files": [],
                    "dependencies": deps,
                });
                zip.start_file("modrinth.index.json", zopts)
                    .map_err(|e| ProviderError::Io(io::Error::other(e.to_string())))?;
                zip.write_all(serde_json::to_string_pretty(&index_json)?.as_bytes())?;

                for sub in ["mods", "config", "resourcepacks", "shaderpacks"] {
                    exported_files += zctx.add_dir(&mut zip, sub)?;
                }
                if options.include_saves {
                    exported_files += zctx.add_dir(&mut zip, "saves")?;
                }
                let options_txt = mc_dir.join("options.txt");
                if options_txt.is_file() {
                    exported_files += zctx.add_file(&mut zip, &options_txt, "options.txt")?;
                }
            }
            ModpackExportMode::ProviderProfile => {
                let mut mod_loaders = Vec::new();
                if !inst.mod_loader.is_vanilla() && !inst.mod_loader.version.is_empty() {
                    mod_loaders.push(serde_json::json!({
                        "id": format!("{}-{}", inst.mod_loader.name, inst.mod_loader.version),
                        "primary": true,
                    }));
                }
                let manifest = serde_json::json!({
                    "minecraft": {
                        "version": inst.version_id,
                        "modLoaders": mod_loaders,
                    },
                    "manifestType": "minecraftModpack",
                    "manifestVersion": 1,
                    "name": inst.name,
                    "version": "1.0.0",
                    "author": "MCW Launcher",
                    "files": [],
                    "overrides": "overrides",
                });
                zip.start_file("manifest.json", zopts)
                    .map_err(|e| ProviderError::Io(io::Error::other(e.to_string())))?;
                zip.write_all(serde_json::to_string_pretty(&manifest)?.as_bytes())?;

                let profile_meta = serde_json::json!({
                    "format": "mcw-provider-profile",
                    "version": 1,
                    "instance": inst,
                });
                zip.start_file("mcw_profile.json", zopts)
                    .map_err(|e| ProviderError::Io(io::Error::other(e.to_string())))?;
                zip.write_all(serde_json::to_string_pretty(&profile_meta)?.as_bytes())?;

                exported_files += zctx.add_dir(&mut zip, "config")?;
                let options_txt = mc_dir.join("options.txt");
                if options_txt.is_file() {
                    exported_files += zctx.add_file(&mut zip, &options_txt, "options.txt")?;
                }
            }
            ModpackExportMode::Portable { full } => {
                let mut export_settings = settings;
                export_settings.disable_mod_repair_and_updates =
                    Some(options.disable_mod_repair_and_updates);
                export_settings.disable_launch_checking = Some(options.disable_launch_checking);
                let pkg_meta = serde_json::json!({
                    "format": "mcwpack",
                    "version": 2,
                    "portable_mode": if full { "full" } else { "smart" },
                    "include_saves": options.include_saves,
                    "disable_mod_repair_and_updates": options.disable_mod_repair_and_updates,
                    "disable_launch_checking": options.disable_launch_checking,
                    "instance": inst,
                    "settings": export_settings,
                });
                zip.start_file("mcw_package.json", zopts)
                    .map_err(|e| ProviderError::Io(io::Error::other(e.to_string())))?;
                zip.write_all(serde_json::to_string_pretty(&pkg_meta)?.as_bytes())?;

                let dirs: &[&str] = if full {
                    &[
                        "mods",
                        "config",
                        "resourcepacks",
                        "shaderpacks",
                        "datapacks",
                        "screenshots",
                    ]
                } else {
                    &["mods", "config", "resourcepacks", "shaderpacks"]
                };
                for sub in dirs {
                    exported_files += zctx.add_dir(&mut zip, sub)?;
                }
                if options.include_saves {
                    exported_files += zctx.add_dir(&mut zip, "saves")?;
                }
                let options_txt = mc_dir.join("options.txt");
                if options_txt.is_file() {
                    exported_files += zctx.add_file(&mut zip, &options_txt, "options.txt")?;
                }
            }
        }

        for extra in &options.extra_included_paths {
            let Some(rel_posix) = normalize_safe_rel_posix(extra) else {
                continue;
            };
            let abs = mc_dir.join(&rel_posix);
            if abs.is_dir() {
                exported_files += zctx.add_dir(&mut zip, &rel_posix)?;
            } else if abs.is_file() {
                exported_files += zctx.add_file(&mut zip, &abs, &rel_posix)?;
            }
        }

        zip.finish()
            .map_err(|e| ProviderError::Io(io::Error::other(e.to_string())))?;
        Ok(exported_files)
    }
}

struct ExportZipContext<'a> {
    mc_dir: &'a Path,
    prefix: &'a str,
    zopts: zip::write::SimpleFileOptions,
    excluded_paths: &'a [String],
    written_zip_paths: HashSet<String>,
}

impl ExportZipContext<'_> {
    fn add_file<W: io::Write + io::Seek>(
        &mut self,
        zip: &mut zip::ZipWriter<W>,
        abs_path: &Path,
        rel_posix: &str,
    ) -> Result<usize> {
        if is_rel_path_excluded(rel_posix, self.excluded_paths) {
            return Ok(0);
        }
        let zip_path = format!("{}{}", self.prefix, rel_posix);
        if !self.written_zip_paths.insert(zip_path.clone()) {
            return Ok(0);
        }
        zip.start_file(&zip_path, self.zopts)
            .map_err(|e| ProviderError::Io(io::Error::other(e.to_string())))?;
        let mut src = io::BufReader::with_capacity(64 * 1024, File::open(abs_path)?);
        io::copy(&mut src, zip)?;
        Ok(1)
    }

    fn add_dir<W: io::Write + io::Seek>(
        &mut self,
        zip: &mut zip::ZipWriter<W>,
        sub: &str,
    ) -> Result<usize> {
        let dir = self.mc_dir.join(sub);
        if !dir.is_dir() {
            return Ok(0);
        }
        let mut count = 0usize;
        for entry in walkdir::WalkDir::new(&dir).into_iter().flatten() {
            if !entry.file_type().is_file() {
                continue;
            }
            let Ok(rel) = entry.path().strip_prefix(self.mc_dir) else {
                continue;
            };
            let rel_posix = rel.to_string_lossy().replace('\\', "/");
            count += self.add_file(zip, entry.path(), &rel_posix)?;
        }
        Ok(count)
    }
}

fn default_included_dirs_for_mode(
    mode: ModpackExportMode,
    include_saves: bool,
) -> Vec<&'static str> {
    let mut dirs = match mode {
        ModpackExportMode::Mrpack => vec!["mods", "config", "resourcepacks", "shaderpacks"],
        ModpackExportMode::ProviderProfile => vec!["config"],
        ModpackExportMode::Portable { full: false } => {
            vec!["mods", "config", "resourcepacks", "shaderpacks"]
        }
        ModpackExportMode::Portable { full: true } => vec![
            "mods",
            "config",
            "resourcepacks",
            "shaderpacks",
            "datapacks",
            "screenshots",
        ],
    };
    if include_saves && !matches!(mode, ModpackExportMode::ProviderProfile) {
        dirs.push("saves");
    }
    dirs
}

fn dir_tree_stats(dir: &Path) -> (usize, u64) {
    let mut files = 0usize;
    let mut bytes = 0u64;
    for entry in walkdir::WalkDir::new(dir).into_iter().flatten() {
        if entry.file_type().is_file() {
            files += 1;
            bytes = bytes.saturating_add(entry.metadata().map(|m| m.len()).unwrap_or(0));
        }
    }
    (files, bytes)
}

fn normalize_safe_rel_posix(raw: &str) -> Option<String> {
    let trimmed = raw.trim().replace('\\', "/");
    let stripped = trimmed.trim_matches('/');
    if stripped.is_empty() {
        return None;
    }
    let mut parts = Vec::new();
    for seg in stripped.split('/') {
        if seg.is_empty() || seg == "." || seg == ".." || seg.contains(':') {
            return None;
        }
        parts.push(seg);
    }
    Some(parts.join("/"))
}

fn is_rel_path_excluded(rel_posix: &str, excluded_paths: &[String]) -> bool {
    let Some(norm_rel) = normalize_safe_rel_posix(rel_posix) else {
        return true;
    };
    for raw_ex in excluded_paths {
        let Some(ex) = normalize_safe_rel_posix(raw_ex) else {
            continue;
        };
        if norm_rel == ex || norm_rel.starts_with(&format!("{ex}/")) {
            return true;
        }
    }
    false
}

fn normalize_mod_filename(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    let replaced = lower.replace("%20", " ").replace('+', " ");
    // Strip browser duplicate suffix like " (1)" before extension: "foo (1).jar" -> "foo.jar"
    if let Some((stem, ext)) = replaced.rsplit_once('.') {
        let trimmed_stem = strip_duplicate_suffix(stem);
        format!("{trimmed_stem}.{ext}")
    } else {
        replaced
    }
}

fn strip_duplicate_suffix(stem: &str) -> &str {
    if let Some(without_close) = stem.strip_suffix(')') {
        if let Some((prefix, digits)) = without_close.rsplit_once(" (") {
            if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) {
                return prefix;
            }
        }
    }
    stem
}

fn find_matching_download(expected: &str, entries: &[(String, PathBuf)]) -> Option<PathBuf> {
    let expected_norm = normalize_mod_filename(expected);
    entries
        .iter()
        .find(|(name, _)| normalize_mod_filename(name) == expected_norm)
        .map(|(_, path)| path.clone())
}

/// Canonicalize a modloader name and defensively strip redundant prefixes from its version string
/// (matching MCW Launcher Python's `ModLoaderManager.resolve` and `LOADER_ALIASES`).
pub fn normalize_modloader(loader_name: &str, raw_version: &str, game_version: &str) -> ModLoader {
    let cleaned_name: String = loader_name
        .trim()
        .to_ascii_lowercase()
        .chars()
        .filter(|c| !matches!(c, ' ' | '_' | '-'))
        .collect();
    let canonical = match cleaned_name.as_str() {
        "" | "vanilla" | "minecraft" | "none" => return ModLoader::vanilla(),
        "fabric" | "fabricloader" => "fabric",
        "quilt" | "quiltloader" => "quilt",
        "babric" | "babricloader" => "babric",
        "ornithe" | "ornithemc" | "ornitheloader" => "ornithe",
        "legacyfabric" | "legacyfabricloader" => "legacyfabric",
        "forge" | "minecraftforge" => "forge",
        "neoforge" | "neoforged" | "neo" => "neoforge",
        other => other,
    };

    let mut ver = raw_version.trim().to_string();
    // 1. Strip `<loader_name>-` prefix (e.g. `forge-47.3.0` -> `47.3.0`)
    for prefix in [
        format!("{canonical}-"),
        format!("{canonical}/"),
        format!("{canonical}_"),
    ] {
        if ver.len() > prefix.len() && ver[..prefix.len()].eq_ignore_ascii_case(&prefix) {
            ver = ver[prefix.len()..].trim().to_string();
        }
    }
    // 2. For fabric/quilt, strip redundant `loader-` prefix (e.g. `fabric-loader-0.16.9` -> `0.16.9`)
    if matches!(
        canonical,
        "fabric" | "quilt" | "babric" | "ornithe" | "legacyfabric"
    ) && ver.len() > 7
        && ver[..7].eq_ignore_ascii_case("loader-")
    {
        ver = ver[7..].trim().to_string();
    }
    // 3. Strip `<game_version>-` prefix (e.g. `1.20.1-47.3.0` -> `47.3.0`)
    let gv = game_version.trim();
    if !gv.is_empty() {
        let gv_prefix = format!("{gv}-");
        if ver.len() > gv_prefix.len() && ver[..gv_prefix.len()].eq_ignore_ascii_case(&gv_prefix) {
            ver = ver[gv_prefix.len()..].trim().to_string();
        }
    }

    let ver_lower = ver.to_ascii_lowercase();
    if matches!(
        ver_lower.as_str(),
        "" | "-1" | "auto" | "latest" | "recommended" | "none"
    ) {
        ver = String::new();
    }

    ModLoader {
        name: canonical.to_string(),
        version: ver,
    }
}

pub(crate) fn parse_mrpack_loader(deps: &HashMap<String, String>, game_version: &str) -> ModLoader {
    for (key, loader) in [
        ("fabric-loader", "fabric"),
        ("quilt-loader", "quilt"),
        ("neoforge", "neoforge"),
        ("forge", "forge"),
    ] {
        if let Some(v) = deps.get(key) {
            return normalize_modloader(loader, v, game_version);
        }
    }
    ModLoader::vanilla()
}

pub(crate) fn parse_cf_loader(loaders: &[CfModLoader], game_version: &str) -> ModLoader {
    let chosen = loaders
        .iter()
        .find(|l| l.primary)
        .or_else(|| loaders.first());
    let Some(entry) = chosen else {
        return ModLoader::vanilla();
    };
    parse_cf_loader_id(&entry.id, game_version)
}

/// Parse CurseForge `modLoaders[].id` (e.g. `"fabric-loader-0.16.9"`, `"forge-1.20.1-47.3.0"`,
/// `"neoforge-21.1.72"`, `"quilt-loader-0.27.0"`, `"forge"`) matching Python's `_parse_loader_id`.
pub fn parse_cf_loader_id(raw_id: &str, game_version: &str) -> ModLoader {
    let text = raw_id.trim();
    if text.is_empty() {
        return ModLoader::vanilla();
    }
    let lower = text.to_ascii_lowercase();
    // Ordered longest-first so `fabric-loader` / `neoforged` / `minecraftforge` match before shorter aliases.
    const ALIASES: &[(&str, &str)] = &[
        ("minecraftforge", "forge"),
        ("fabric-loader", "fabric"),
        ("quilt-loader", "quilt"),
        ("neoforged", "neoforge"),
        ("neoforge", "neoforge"),
        ("fabric", "fabric"),
        ("quilt", "quilt"),
        ("forge", "forge"),
        ("neo", "neoforge"),
    ];
    for &(alias, canonical) in ALIASES {
        if lower == alias {
            return normalize_modloader(canonical, "", game_version);
        }
        if lower.starts_with(alias) {
            let rest = &text[alias.len()..];
            if let Some(first_ch) = rest.chars().next() {
                if matches!(first_ch, '-' | '/' | '_' | ' ') {
                    return normalize_modloader(canonical, &rest[1..], game_version);
                }
            }
        }
    }
    if let Some((kind, ver)) = text.split_once('-') {
        normalize_modloader(kind, ver, game_version)
    } else {
        ModLoader::vanilla()
    }
}

/// Extract an embedded instance icon from an imported archive if present
/// (matching Python's `apply_embedded_archive_artwork`).
fn extract_embedded_instance_icon(archive_path: &Path, store: &InstanceStore, instance_id: &str) {
    let Ok(file) = File::open(archive_path) else {
        return;
    };
    let Ok(mut archive) = ZipArchive::new(io::BufReader::new(file)) else {
        return;
    };
    const PREFIXES: &[&str] = &[
        ".mcw/instance-icon.",
        "mcw/instance-icon.",
        "overrides/.mcw/instance-icon.",
        "overrides/mcw/instance-icon.",
    ];
    let matched_name: Option<String> = archive
        .file_names()
        .find(|raw| {
            if raw.ends_with('/') || raw.ends_with('\\') {
                return false;
            }
            let name = raw.replace('\\', "/");
            PREFIXES.iter().any(|p| name.starts_with(p))
                || name == "icon.png"
                || name == "overrides/icon.png"
        })
        .map(str::to_string);
    if let Some(name) = matched_name {
        if let Ok(mut entry) = archive.by_name(&name) {
            if !entry.is_dir() {
                let mut buf = Vec::with_capacity((entry.size() as usize).min(1024 * 1024));
                if io::Read::read_to_end(&mut entry, &mut buf).is_ok() && !buf.is_empty() {
                    let _ =
                        store.set_instance_icon_bytes_with_origin(instance_id, &buf, "embedded");
                }
            }
        }
    }
}

pub(crate) fn extract_overrides(
    archive_path: &Path,
    prefixes: &[&str],
    mc_dir: &Path,
) -> Result<usize> {
    extract_overrides_filtered(archive_path, prefixes, mc_dir, &[])
}

pub(crate) fn extract_overrides_filtered(
    archive_path: &Path,
    prefixes: &[&str],
    mc_dir: &Path,
    skip_prefixes: &[&str],
) -> Result<usize> {
    let file = File::open(archive_path)?;
    let mut archive = ZipArchive::new(io::BufReader::new(file))
        .map_err(|e| ProviderError::Io(io::Error::other(e.to_string())))?;

    let mut extracted = 0usize;
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| ProviderError::Io(io::Error::other(e.to_string())))?;
        let name = entry.name().replace('\\', "/");
        let matched_rel = prefixes
            .iter()
            .find_map(|p| name.strip_prefix(p))
            .unwrap_or("");
        if matched_rel.is_empty() {
            continue;
        }
        let rel_lower = matched_rel.to_ascii_lowercase();
        if skip_prefixes
            .iter()
            .any(|sp| rel_lower == *sp || rel_lower.starts_with(sp))
        {
            continue;
        }
        let target = safe_join_under(mc_dir, matched_rel)?;
        if entry.is_dir() {
            fs::create_dir_all(&target)?;
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut out = io::BufWriter::with_capacity(64 * 1024, File::create(&target)?);
        io::copy(&mut entry, &mut out)?;
        io::Write::flush(&mut out)?;
        extracted += 1;
    }
    Ok(extracted)
}

#[derive(Debug, Default)]
struct PrismInstanceCfg {
    name: Option<String>,
    notes: Option<String>,
    icon_key: Option<String>,
    intended_version: Option<String>,
    min_mem_mb: Option<u32>,
    max_mem_mb: Option<u32>,
    jvm_args: Vec<String>,
}

fn find_prism_prefix<R: io::Read + io::Seek>(archive: &mut ZipArchive<R>) -> Option<String> {
    let mut best_cfg_prefix: Option<String> = None;
    let mut best_pack_prefix: Option<String> = None;

    for raw in archive.file_names() {
        if raw.ends_with('/') || raw.ends_with('\\') {
            continue;
        }
        let name = raw.replace('\\', "/");
        let clean = name.trim_start_matches('/');
        if clean == "mmc-pack.json" {
            return Some(String::new());
        }
        if clean == "instance.cfg" && best_cfg_prefix.is_none() {
            best_cfg_prefix = Some(String::new());
        }
        if let Some(prefix) = clean.strip_suffix("mmc-pack.json") {
            let depth = prefix.matches('/').count();
            if depth <= 1 && best_pack_prefix.is_none() {
                best_pack_prefix = Some(prefix.to_string());
            }
        } else if let Some(prefix) = clean.strip_suffix("instance.cfg") {
            let depth = prefix.matches('/').count();
            if depth <= 1 && best_cfg_prefix.is_none() {
                best_cfg_prefix = Some(prefix.to_string());
            }
        }
    }

    best_pack_prefix.or(best_cfg_prefix)
}

fn parse_prism_instance_cfg(raw: &str) -> PrismInstanceCfg {
    let mut out = PrismInstanceCfg::default();
    let mut override_mem = true;
    let mut override_args = true;
    let mut min_mem = None;
    let mut max_mem = None;
    let mut jvm_args_raw = None;

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('[') {
            continue;
        }
        let Some((k, v)) = trimmed.split_once('=') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        match key {
            "name" if !val.is_empty() => out.name = Some(val.to_string()),
            "iconKey" if !val.is_empty() => out.icon_key = Some(val.to_string()),
            "notes" if !val.is_empty() => {
                out.notes = Some(val.replace("\\n", "\n").replace("\\\\", "\\"));
            }
            "IntendedVersion" if !val.is_empty() => out.intended_version = Some(val.to_string()),
            "OverrideMemory" => override_mem = val.eq_ignore_ascii_case("true"),
            "MinMemAlloc" => min_mem = val.parse::<u32>().ok(),
            "MaxMemAlloc" => max_mem = val.parse::<u32>().ok(),
            "OverrideJavaArgs" => override_args = val.eq_ignore_ascii_case("true"),
            "JvmArgs" if !val.is_empty() => jvm_args_raw = Some(val.to_string()),
            _ => {}
        }
    }

    if override_mem {
        out.min_mem_mb = min_mem;
        out.max_mem_mb = max_mem;
    }
    if override_args {
        if let Some(raw_args) = jvm_args_raw {
            out.jvm_args = raw_args.split_whitespace().map(str::to_string).collect();
        }
    }
    out
}

pub(crate) fn safe_join_under(base: &Path, relative: &str) -> Result<PathBuf> {
    let normalized = relative.replace('\\', "/");
    let mut out = base.to_path_buf();
    for comp in Path::new(&normalized).components() {
        match comp {
            Component::Normal(p) => {
                if p.to_string_lossy().contains(':') {
                    return Err(ProviderError::Io(io::Error::other(format!(
                        "Unsafe modpack path: {relative}"
                    ))));
                }
                out.push(p);
            }
            _ => {
                return Err(ProviderError::Io(io::Error::other(format!(
                    "Unsafe modpack path: {relative}"
                ))));
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::tempdir;
    use zip::write::SimpleFileOptions;
    use zip::ZipWriter;

    #[tokio::test]
    async fn installs_mrpack_with_overrides_and_loader_metadata() {
        let dir = tempdir().unwrap();
        let paths = LauncherPaths::portable(dir.path());
        paths.initialize().unwrap();

        let mrpack = dir.path().join("demo.mrpack");
        {
            let mut zip = ZipWriter::new(File::create(&mrpack).unwrap());
            zip.start_file("modrinth.index.json", SimpleFileOptions::default())
                .unwrap();
            zip.write_all(
                br#"{
                    "name": "Demo Pack",
                    "dependencies": { "minecraft": "1.21.4", "fabric-loader": "0.16.10" },
                    "files": []
                }"#,
            )
            .unwrap();
            zip.start_file("overrides/options.txt", SimpleFileOptions::default())
                .unwrap();
            zip.write_all(b"fov:0.5\n").unwrap();
            zip.finish().unwrap();
        }

        let downloader = DownloadClient::new().unwrap();
        let report = ModpackInstaller::install_from_archive(
            &paths,
            &mrpack,
            Some("my-pack"),
            &downloader,
            None,
        )
        .await
        .unwrap();

        assert_eq!(report.instance_id, "my-pack");
        assert_eq!(report.game_version, "1.21.4");
        assert_eq!(report.loader.name, "fabric");
        assert_eq!(report.extracted_overrides, 1);
        assert_eq!(
            fs::read_to_string(paths.minecraft_dir("my-pack").join("options.txt")).unwrap(),
            "fov:0.5\n"
        );
    }

    #[test]
    fn scans_and_imports_manual_downloads_with_browser_suffix_and_ignores_partial() {
        let dir = tempdir().unwrap();
        let paths = LauncherPaths::portable(dir.path());
        paths.initialize().unwrap();
        let inst_dir = paths.instance_dir("rlcraft");
        fs::create_dir_all(&inst_dir).unwrap();

        let dl_dir = dir.path().join("Downloads");
        fs::create_dir_all(&dl_dir).unwrap();
        // Browser duplicate suffix match
        fs::write(dl_dir.join("OptOutMod-1.0 (1).jar"), b"fake-jar-bytes").unwrap();
        // Incomplete browser partial download must be ignored
        fs::write(dl_dir.join("SecondMod-2.0.jar.crdownload"), b"partial").unwrap();

        let items = vec![
            ManualDownloadItem {
                mod_id: 100,
                file_id: 200,
                file_name: "OptOutMod-1.0.jar".to_string(),
                website_url: "https://example.com/1".to_string(),
            },
            ManualDownloadItem {
                mod_id: 101,
                file_id: 201,
                file_name: "SecondMod-2.0.jar".to_string(),
                website_url: "https://example.com/2".to_string(),
            },
        ];

        let (resolved, remaining) =
            ModpackInstaller::scan_and_import_manual_downloads(&paths, "rlcraft", &items, &dl_dir)
                .unwrap();
        assert_eq!(resolved, 1);
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].file_name, "SecondMod-2.0.jar");
        assert!(paths
            .minecraft_dir("rlcraft")
            .join("mods")
            .join("OptOutMod-1.0.jar")
            .is_file());
        // Still persisted as incomplete
        assert_eq!(
            ModpackInstaller::load_pending_manual_downloads(&paths, "rlcraft").len(),
            1
        );

        // Now complete the second file
        fs::write(dl_dir.join("SecondMod-2.0.jar"), b"jar2").unwrap();
        let (resolved2, remaining2) = ModpackInstaller::scan_and_import_manual_downloads(
            &paths, "rlcraft", &remaining, &dl_dir,
        )
        .unwrap();
        assert_eq!(resolved2, 1);
        assert!(remaining2.is_empty());
        assert!(ModpackInstaller::load_pending_manual_downloads(&paths, "rlcraft").is_empty());
    }

    #[test]
    fn exports_instance_to_valid_mrpack_and_skips_saves() {
        let dir = tempdir().unwrap();
        let paths = LauncherPaths::portable(dir.path());
        paths.initialize().unwrap();

        let store = InstanceStore::new(&paths);
        store
            .create_instance(
                "export-test",
                "1.21.4",
                ModLoader {
                    name: "fabric".to_string(),
                    version: "0.16.10".to_string(),
                },
            )
            .unwrap();
        let mc = paths.minecraft_dir("export-test");
        fs::create_dir_all(mc.join("mods")).unwrap();
        fs::create_dir_all(mc.join("saves/world1")).unwrap();
        fs::write(mc.join("mods/demo.jar"), b"jar-bytes").unwrap();
        fs::write(mc.join("saves/world1/level.dat"), b"save-bytes").unwrap();

        let out = dir.path().join("export-test.mrpack");
        let count = ModpackInstaller::export_to_mrpack(&paths, "export-test", &out).unwrap();
        assert_eq!(count, 1);
        assert!(out.is_file());

        let mut zip = ZipArchive::new(File::open(&out).unwrap()).unwrap();
        assert!(zip.by_name("modrinth.index.json").is_ok());
        assert!(zip.by_name("overrides/mods/demo.jar").is_ok());
        assert!(zip.by_name("overrides/saves/world1/level.dat").is_err());
    }

    #[test]
    fn normalizes_modpack_loaders_matching_python() {
        let l1 = parse_cf_loader_id("fabric-loader-0.16.9", "1.21.4");
        assert_eq!(l1.name, "fabric");
        assert_eq!(l1.version, "0.16.9");

        let l2 = parse_cf_loader_id("forge-1.20.1-47.3.0", "1.20.1");
        assert_eq!(l2.name, "forge");
        assert_eq!(l2.version, "47.3.0");

        let l3 = parse_cf_loader_id("quilt-loader-0.27.0", "1.20.1");
        assert_eq!(l3.name, "quilt");
        assert_eq!(l3.version, "0.27.0");

        let l4 = parse_cf_loader_id("neoforged-21.1.72", "1.21.1");
        assert_eq!(l4.name, "neoforge");
        assert_eq!(l4.version, "21.1.72");

        let l5 = normalize_modloader("FabricLoader", "loader-0.16.10", "1.21.4");
        assert_eq!(l5.name, "fabric");
        assert_eq!(l5.version, "0.16.10");

        let l6 = normalize_modloader("MinecraftForge", "1.20.1-47.2.20", "1.20.1");
        assert_eq!(l6.name, "forge");
        assert_eq!(l6.version, "47.2.20");

        let l7 = parse_cf_loader_id("forge", "1.20.1");
        assert_eq!(l7.name, "forge");
        assert_eq!(l7.version, "");
    }

    #[tokio::test]
    async fn exports_and_imports_mcwpack_portable() {
        let dir = tempdir().unwrap();
        let paths = LauncherPaths::portable(dir.path());
        paths.initialize().unwrap();

        let store = InstanceStore::new(&paths);
        store
            .create_instance(
                "portable-src",
                "1.21.4",
                ModLoader {
                    name: "fabric".to_string(),
                    version: "0.16.10".to_string(),
                },
            )
            .unwrap();
        let mc = paths.minecraft_dir("portable-src");
        fs::create_dir_all(mc.join("mods")).unwrap();
        fs::write(mc.join("mods/sodium.jar"), b"sodium-bytes").unwrap();

        let out = dir.path().join("portable-src.mcwpack");
        ModpackInstaller::export_instance(
            &paths,
            "portable-src",
            &out,
            &ModpackExportOptions {
                mode: ModpackExportMode::Portable { full: false },
                include_saves: false,
                disable_mod_repair_and_updates: true,
                disable_launch_checking: false,
                ..ModpackExportOptions::default()
            },
        )
        .unwrap();

        let dl = DownloadClient::new().unwrap();
        let rep = ModpackInstaller::install_from_archive(
            &paths,
            &out,
            Some("portable-imported"),
            &dl,
            None,
        )
        .await
        .unwrap();
        assert_eq!(rep.instance_id, "portable-imported");
        assert_eq!(rep.loader.name, "fabric");
        assert!(paths
            .minecraft_dir("portable-imported")
            .join("mods/sodium.jar")
            .is_file());
        let imported_settings = mcw_storage::InstanceStore::new(&paths)
            .load_settings(&rep.instance_id)
            .unwrap();
        assert_eq!(imported_settings.disable_launch_checking, Some(false));
    }

    #[test]
    fn inspects_optional_files_from_mrpack_and_curseforge_archives() {
        let dir = tempdir().unwrap();
        let mrpack = dir.path().join("opt.mrpack");
        {
            let mut zip = ZipWriter::new(File::create(&mrpack).unwrap());
            zip.start_file("modrinth.index.json", SimpleFileOptions::default())
                .unwrap();
            zip.write_all(
                br#"{
                    "name": "Opt Pack",
                    "dependencies": { "minecraft": "1.21.4", "fabric-loader": "0.16.10" },
                    "files": [
                        { "path": "mods/req.jar", "env": { "client": "required" } },
                        { "path": "mods/shader-opt.jar", "env": { "client": "optional" } }
                    ]
                }"#,
            )
            .unwrap();
            zip.finish().unwrap();
        }
        let mr_opts = ModpackInstaller::inspect_optional_files(&mrpack).unwrap();
        assert_eq!(mr_opts.len(), 1);
        assert_eq!(mr_opts[0].path, "mods/shader-opt.jar");

        let cf_zip = dir.path().join("cf_opt.zip");
        {
            let mut zip = ZipWriter::new(File::create(&cf_zip).unwrap());
            zip.start_file("manifest.json", SimpleFileOptions::default())
                .unwrap();
            zip.write_all(
                br#"{
                    "name": "CF Opt",
                    "minecraft": { "version": "1.20.1", "modLoaders": [] },
                    "files": [
                        { "projectID": 10, "fileID": 100, "required": true },
                        { "projectID": 20, "fileID": 200, "required": false }
                    ]
                }"#,
            )
            .unwrap();
            zip.finish().unwrap();
        }
        let cf_opts = ModpackInstaller::inspect_optional_files(&cf_zip).unwrap();
        assert_eq!(cf_opts.len(), 1);
        assert_eq!(cf_opts[0].id, "20:200");
        assert_eq!(inspect_archive_name(&mrpack).as_deref(), Some("Opt Pack"));
        assert_eq!(inspect_archive_name(&cf_zip).as_deref(), Some("CF Opt"));
    }

    #[test]
    fn shortens_long_modpack_names_only_when_needed() {
        assert_eq!(
            suggest_short_instance_name("DeceasedCraft", 36),
            "DeceasedCraft"
        );
        assert_eq!(
            suggest_short_instance_name("Cobblemon: Star Academy", 36),
            "Cobblemon Star Academy"
        );
        let long = "DeceasedCraft - Urban Zombie Apocalypse [v5.5.10] (Forge 1.20.1)";
        let short = suggest_short_instance_name(long, 36);
        assert!(short.chars().count() <= 36);
        assert!(short.contains("DeceasedCraft"));
    }

    #[tokio::test]
    async fn imports_prism_and_multimc_zip_preserving_loader_notes_and_files() {
        let dir = tempdir().unwrap();
        let paths = LauncherPaths::portable(dir.path().join("mcw"));
        paths.initialize().unwrap();

        let prism_zip = dir.path().join("prism-pack.zip");
        {
            let mut zip = ZipWriter::new(File::create(&prism_zip).unwrap());
            zip.start_file("MyPrismPack/instance.cfg", SimpleFileOptions::default())
                .unwrap();
            zip.write_all(
                b"InstanceType=OneSix\nname=Prism Fabric SMP\nnotes=IP: play.example.net\\nRemember backup!\nOverrideMemory=true\nMinMemAlloc=1024\nMaxMemAlloc=4096\nOverrideJavaArgs=true\nJvmArgs=-XX:+UseG1GC -DsomeFlag=true\n",
            )
            .unwrap();
            zip.start_file("MyPrismPack/mmc-pack.json", SimpleFileOptions::default())
                .unwrap();
            zip.write_all(
                br#"{
                    "formatVersion": 1,
                    "components": [
                        { "uid": "net.minecraft", "version": "1.20.4" },
                        { "uid": "net.fabricmc.fabric-loader", "version": "0.15.11" }
                    ]
                }"#,
            )
            .unwrap();
            zip.start_file(
                "MyPrismPack/.minecraft/mods/sodium.jar",
                SimpleFileOptions::default(),
            )
            .unwrap();
            zip.write_all(b"mod-jar-bytes").unwrap();
            zip.start_file(
                "MyPrismPack/.minecraft/saves/world1/level.dat",
                SimpleFileOptions::default(),
            )
            .unwrap();
            zip.write_all(b"level-bytes").unwrap();
            zip.finish().unwrap();
        }

        assert_eq!(
            inspect_archive_name(&prism_zip).as_deref(),
            Some("Prism Fabric SMP")
        );

        let dl = DownloadClient::new().unwrap();
        let report = ModpackInstaller::install_from_archive_with_options(
            &paths,
            &prism_zip,
            None,
            &dl,
            None,
            &ModpackInstallOptions::default(),
            None,
        )
        .await
        .unwrap();

        assert_eq!(report.game_version, "1.20.4");
        assert_eq!(report.loader.name, "fabric");
        assert_eq!(report.loader.version, "0.15.11");
        assert!(paths
            .minecraft_dir(&report.instance_id)
            .join("mods/sodium.jar")
            .is_file());
        assert!(paths
            .minecraft_dir(&report.instance_id)
            .join("saves/world1/level.dat")
            .is_file());
        let notes =
            fs::read_to_string(paths.instance_dir(&report.instance_id).join("notes.txt")).unwrap();
        assert_eq!(notes, "IP: play.example.net\nRemember backup!");
        let store = InstanceStore::new(&paths);
        let settings = store.load_settings(&report.instance_id).unwrap();
        assert_eq!(settings.max_memory, 4096);
        assert_eq!(
            settings.jvm_arguments,
            vec!["-XX:+UseG1GC", "-DsomeFlag=true"]
        );
    }

    #[test]
    fn export_instance_respects_selective_exclusions_and_extra_includes() {
        let dir = tempfile::tempdir().unwrap();
        let paths = LauncherPaths::portable(dir.path().join("mcw"));
        paths.initialize().unwrap();
        let store = InstanceStore::new(&paths);
        let (inst, _) = store
            .create_instance("sel-exp", "1.20.1", ModLoader::vanilla())
            .unwrap();
        let inst_id = &inst.instance_id;
        let mc = paths.minecraft_dir(inst_id);
        fs::create_dir_all(mc.join("mods")).unwrap();
        fs::create_dir_all(mc.join("config")).unwrap();
        fs::create_dir_all(mc.join("kubejs")).unwrap();
        fs::write(mc.join("mods/keep.jar"), b"keep").unwrap();
        fs::write(mc.join("mods/skip.jar"), b"skip").unwrap();
        fs::write(mc.join("config/app.toml"), b"cfg").unwrap();
        fs::write(mc.join("kubejs/script.js"), b"script").unwrap();
        fs::write(mc.join("servers.dat"), b"srv").unwrap();
        fs::write(mc.join("options.txt"), b"fov:0.0").unwrap();

        let candidates = ModpackInstaller::scan_export_candidates(
            &paths,
            inst_id,
            ModpackExportMode::Mrpack,
            false,
        );
        assert!(candidates
            .iter()
            .any(|e| e.rel_path == "mods" && e.default_included));
        assert!(candidates
            .iter()
            .any(|e| e.rel_path == "mods/skip.jar" && e.default_included));
        assert!(candidates
            .iter()
            .any(|e| e.rel_path == "kubejs" && !e.default_included));
        assert!(candidates
            .iter()
            .any(|e| e.rel_path == "servers.dat" && !e.default_included));

        let out = dir.path().join("selective.mrpack");
        ModpackInstaller::export_instance(
            &paths,
            inst_id,
            &out,
            &ModpackExportOptions {
                mode: ModpackExportMode::Mrpack,
                include_saves: false,
                disable_mod_repair_and_updates: true,
                disable_launch_checking: true,
                excluded_paths: vec!["mods/skip.jar".to_string(), "config".to_string()],
                extra_included_paths: vec![
                    "kubejs".to_string(),
                    "kubejs/script.js".to_string(),
                    "servers.dat".to_string(),
                ],
            },
        )
        .unwrap();

        let archive = ZipArchive::new(File::open(&out).unwrap()).unwrap();
        let names: Vec<&str> = archive.file_names().collect();
        assert!(names.contains(&"overrides/mods/keep.jar"));
        assert!(!names.contains(&"overrides/mods/skip.jar"));
        assert!(!names.contains(&"overrides/config/app.toml"));
        assert!(names.contains(&"overrides/kubejs/script.js"));
        assert!(names.contains(&"overrides/servers.dat"));
        assert!(names.contains(&"overrides/options.txt"));
        assert_eq!(
            names
                .iter()
                .filter(|&&n| n == "overrides/kubejs/script.js")
                .count(),
            1
        );
    }

    #[tokio::test]
    async fn imports_bta_prism_zip_preserving_patches_jarmods_and_local_libraries() {
        let dir = tempfile::tempdir().unwrap();
        let paths = LauncherPaths::portable(dir.path().join("mcw"));
        paths.initialize().unwrap();

        let zip_path = dir.path().join("BTA-7.2_01.zip");
        {
            let file = File::create(&zip_path).unwrap();
            let mut writer = zip::ZipWriter::new(file);
            let opts = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);
            for (name, data) in [
                (
                    "BTA-7.2_01/instance.cfg",
                    b"name=Better Than Adventure 7.2\nIntendedVersion=b1.7.3\niconKey=v8_0_1\n"
                        .as_slice(),
                ),
                (
                    "BTA-7.2_01/v8_0_1.png",
                    b"\x89PNG\r\n\x1a\nfake-icon".as_slice(),
                ),
                (
                    "BTA-7.2_01/mmc-pack.json",
                    br#"{"components":[{"uid":"net.minecraft","version":"b1.7.3"}]}"#.as_slice(),
                ),
                (
                    "BTA-7.2_01/patches/net.minecraft.json",
                    br#"{"uid":"net.minecraft","version":"b1.7.3"}"#.as_slice(),
                ),
                ("BTA-7.2_01/jarmods/bta-fix.jar", b"jarmod".as_slice()),
                ("BTA-7.2_01/libraries/custom-lib.jar", b"lib".as_slice()),
                ("BTA-7.2_01/.minecraft/options.txt", b"sound:1.0".as_slice()),
            ] {
                writer.start_file(name, opts).unwrap();
                io::Write::write_all(&mut writer, data).unwrap();
            }
            writer.finish().unwrap();
        }

        assert_eq!(
            inspect_archive_name(&zip_path).as_deref(),
            Some("Better Than Adventure 7.2")
        );
        let dl = DownloadClient::new().unwrap();
        let report = ModpackInstaller::install_from_archive(&paths, &zip_path, None, &dl, None)
            .await
            .unwrap();
        assert_eq!(report.game_version, "b1.7.3");
        assert!(report.loader.is_vanilla());

        let inst_dir = paths.instance_dir(&report.instance_id);
        assert!(inst_dir.join("mmc-pack.json").is_file());
        assert!(inst_dir.join("patches/net.minecraft.json").is_file());
        assert!(inst_dir.join("jarmods/bta-fix.jar").is_file());
        assert!(inst_dir.join("libraries/custom-lib.jar").is_file());
        assert!(paths
            .minecraft_dir(&report.instance_id)
            .join("options.txt")
            .is_file());

        let settings = InstanceStore::new(&paths)
            .load_settings(&report.instance_id)
            .unwrap();
        assert_eq!(settings.disable_mod_repair_and_updates, Some(true));
        assert_eq!(settings.disable_launch_checking, Some(true));
        let inst_loaded = InstanceStore::new(&paths)
            .load_instance(&report.instance_id)
            .unwrap();
        assert_eq!(inst_loaded.icon_origin, "embedded");
        assert!(inst_dir.join(&inst_loaded.icon).is_file() || inst_loaded.icon.ends_with(".png"));
    }

    #[tokio::test]
    async fn detects_babric_loader_from_prism_mmc_pack() {
        let dir = tempfile::tempdir().unwrap();
        let paths = LauncherPaths::portable(dir.path().join("mcw"));
        paths.initialize().unwrap();

        let zip_path = dir.path().join("babric-pack.zip");
        {
            let file = File::create(&zip_path).unwrap();
            let mut writer = zip::ZipWriter::new(file);
            let opts = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);
            for (name, data) in [
                ("instance.cfg", b"name=Beta Babric\n".as_slice()),
                (
                    "mmc-pack.json",
                    br#"{"components":[{"uid":"net.minecraft","version":"b1.7.3"},{"uid":"babric.intermediary","version":"b1.7.3"},{"uid":"net.fabricmc.fabric-loader","version":"0.16.10"}]}"#.as_slice(),
                ),
                (".minecraft/options.txt", b"fov:0.0".as_slice()),
            ] {
                writer.start_file(name, opts).unwrap();
                io::Write::write_all(&mut writer, data).unwrap();
            }
            writer.finish().unwrap();
        }

        let dl = DownloadClient::new().unwrap();
        let report = ModpackInstaller::install_from_archive(&paths, &zip_path, None, &dl, None)
            .await
            .unwrap();
        assert_eq!(report.game_version, "b1.7.3");
        assert_eq!(report.loader.name, "babric");
        assert_eq!(report.loader.version, "0.16.10");
    }
}
