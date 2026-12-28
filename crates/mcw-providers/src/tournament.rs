use crate::{ModrinthClient, ProviderError, Result};
use mcw_models::instance::ModLoader;
use mcw_net::{DownloadClient, DownloadRequest};
use mcw_storage::{atomic_write_text, InstanceStore, LauncherPaths};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const TOURNAMENT_SCHEMA_VERSION: u32 = 1;
pub const DEFAULT_TOURNAMENT_INSTANCE_ID: &str = "mcc-championship";
pub const DEFAULT_TOURNAMENT_INSTANCE_NAME: &str = "The MCW '26: MC Championship";
pub const TOURNAMENT_TAG: &str = "tournament";
pub const VANILLA_FALLBACK_TAG: &str = "vanilla-fallback";
pub const TOURNAMENT_RETIREMENT_GRACE_SECS: u64 = 3 * 24 * 60 * 60;
pub const DEFAULT_TOURNAMENT_MANIFEST_URL: &str =
    "https://mcw-download.pages.dev/tournament/manifest.json";
pub const DEFAULT_TOURNAMENT_FALLBACK_URL: &str =
    "https://raw.githubusercontent.com/mahiru7229/mcw-download/main/public/tournament/manifest.json";

const SYNC_STATE_FILE: &str = ".mcc-sync-state.json";
const MANIFEST_CACHE_REL: &str = "tournament/manifest-cache.json";
const RETIREMENT_STATE_REL: &str = "tournament/retirement-state.json";
const HASH_BUF_BYTES: usize = 256 * 1024;
const MANIFEST_TIMEOUT: Duration = Duration::from_secs(10);

fn default_true() -> bool {
    true
}

fn default_instance_id() -> String {
    DEFAULT_TOURNAMENT_INSTANCE_ID.to_string()
}

fn default_java_major() -> u32 {
    25
}

fn default_recommended_ram_mb() -> u32 {
    4096
}

fn default_toggle_hud_key() -> String {
    "H".to_string()
}

/// Optional legacy `server` block retained strictly for backward-compatible manifest parsing.
/// MCW Launcher does not ping or auto-connect to tournament servers.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TournamentServerConfig {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub host: String,
    #[serde(default)]
    pub port: u16,
    #[serde(default)]
    pub auto_connect: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TournamentClientHints {
    #[serde(default = "default_toggle_hud_key")]
    pub key_toggle_hud: String,
    #[serde(default = "default_true")]
    pub vanilla_compatible: bool,
    #[serde(default)]
    pub notes: String,
}

impl Default for TournamentClientHints {
    fn default() -> Self {
        Self {
            key_toggle_hud: default_toggle_hud_key(),
            vanilla_compatible: true,
            notes: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TournamentDefaultConfig {
    pub path: String,
    #[serde(default)]
    pub overwrite: bool,
    #[serde(default)]
    pub content: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TournamentContentEntry {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub file_name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default = "default_true")]
    pub required: bool,
    #[serde(default)]
    pub default_enabled: bool,
    #[serde(default)]
    pub managed_prefix: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub sha256: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub mirrors: Vec<String>,
    #[serde(default)]
    pub modrinth_project: Option<String>,
}

impl TournamentContentEntry {
    pub fn is_mcc_hud_mod(&self) -> bool {
        self.id.eq_ignore_ascii_case("mcc_hud")
            || self
                .managed_prefix
                .to_ascii_lowercase()
                .starts_with("mc-championship-hud")
            || self
                .file_name
                .to_ascii_lowercase()
                .starts_with("mc-championship-hud")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TournamentManifest {
    pub schema_version: u32,
    pub pack_version: String,
    pub event_name: String,
    #[serde(default)]
    pub subtitle: String,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default = "default_instance_id")]
    pub instance_id: String,
    #[serde(default)]
    pub instance_name: String,
    pub minecraft: String,
    pub fabric_loader: String,
    #[serde(default = "default_java_major")]
    pub java_major: u32,
    #[serde(default = "default_recommended_ram_mb")]
    pub recommended_ram_mb: u32,
    #[serde(default)]
    pub server: Option<TournamentServerConfig>,
    #[serde(default)]
    pub mods: Vec<TournamentContentEntry>,
    #[serde(default)]
    pub resource_packs: Vec<TournamentContentEntry>,
    #[serde(default)]
    pub removed_mods: Vec<String>,
    #[serde(default)]
    pub removed_resource_packs: Vec<String>,
    #[serde(default)]
    pub default_configs: Vec<TournamentDefaultConfig>,
    #[serde(default)]
    pub client_only_hints: TournamentClientHints,
}

impl TournamentManifest {
    pub fn effective_instance_id(&self) -> String {
        let trimmed = self.instance_id.trim();
        if !trimmed.is_empty() && is_safe_single_name(trimmed) {
            trimmed.to_string()
        } else {
            DEFAULT_TOURNAMENT_INSTANCE_ID.to_string()
        }
    }

    pub fn effective_instance_name(&self) -> String {
        let trimmed = self.instance_name.trim();
        if !trimmed.is_empty() {
            trimmed.to_string()
        } else if !self.event_name.trim().is_empty() {
            self.event_name.trim().to_string()
        } else {
            DEFAULT_TOURNAMENT_INSTANCE_NAME.to_string()
        }
    }

    pub fn vanilla_fallback_instance_id(&self) -> String {
        format!("{}-vanilla", self.effective_instance_id())
    }

    pub fn has_mcc_hud_mod(&self) -> bool {
        self.mods.iter().any(TournamentContentEntry::is_mcc_hud_mod)
    }
}

#[derive(Debug, Clone)]
pub enum TournamentManifestSource {
    RemoteUrls { urls: Vec<String> },
    LocalFile(PathBuf),
}

impl TournamentManifestSource {
    pub fn official_default() -> Self {
        Self::RemoteUrls {
            urls: vec![
                DEFAULT_TOURNAMENT_MANIFEST_URL.to_string(),
                DEFAULT_TOURNAMENT_FALLBACK_URL.to_string(),
            ],
        }
    }
}

#[derive(Debug, Clone)]
pub struct LoadedTournamentManifest {
    pub manifest: TournamentManifest,
    pub source_label: String,
    pub resolved_url: Option<String>,
    pub from_offline_cache: bool,
    pub local_base_dir: Option<PathBuf>,
}

#[derive(Debug, Clone, Default)]
pub struct TournamentSyncOptions {
    pub enabled_optional_mods: HashSet<String>,
    pub enabled_optional_packs: HashSet<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TournamentSyncState {
    #[serde(default)]
    pack_version: String,
    #[serde(default)]
    synced_at: String,
    #[serde(default)]
    source_label: String,
    #[serde(default)]
    managed_mod_files: Vec<String>,
    #[serde(default)]
    managed_pack_files: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct TournamentLocalStatus {
    pub instance_exists: bool,
    pub instance_id: String,
    pub installed_pack_version: Option<String>,
    pub last_synced_at: Option<String>,
    pub missing_count: usize,
    pub outdated_count: usize,
    pub prune_count: usize,
    pub installed_mod_files: HashSet<String>,
    pub installed_pack_files: HashSet<String>,
}

impl TournamentLocalStatus {
    pub fn is_up_to_date(&self, manifest: &TournamentManifest) -> bool {
        self.instance_exists
            && self.installed_pack_version.as_deref() == Some(manifest.pack_version.as_str())
            && self.missing_count == 0
            && self.outdated_count == 0
            && self.prune_count == 0
    }
}

#[derive(Debug, Clone)]
pub struct TournamentSyncReport {
    pub instance_id: String,
    pub pack_version: String,
    pub downloaded: usize,
    pub verified: usize,
    pub pruned: usize,
    pub configs_written: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetiredTournamentInstance {
    pub instance_id: String,
    pub instance_name: String,
    pub retired_since_unix: u64,
    pub delete_at_unix: u64,
    pub remaining_secs: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TournamentRetirementReport {
    pub pending: Vec<RetiredTournamentInstance>,
    pub auto_deleted: Vec<String>,
    pub deferred_busy: Vec<String>,
}

pub fn format_retirement_remaining(secs: u64) -> String {
    if secs < 60 {
        return "< 1m".to_string();
    }
    let days = secs / 86_400;
    let hours = (secs % 86_400) / 3_600;
    let mins = (secs % 3_600) / 60;
    if days > 0 {
        format!("{days}d {hours}h")
    } else if hours > 0 {
        format!("{hours}h {mins}m")
    } else {
        format!("{mins}m")
    }
}

/// Exact mirror of `io.mcchampionship.client.state.MccHudConfig` (`config/mcc_hud.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MccHudConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_true")]
    pub custom_bars_enabled: bool,
    #[serde(default = "default_true")]
    pub kill_feed_enabled: bool,
    #[serde(default = "default_true")]
    pub kill_banner_enabled: bool,
    #[serde(default = "default_true")]
    pub game_badge_enabled: bool,
    #[serde(default = "default_true")]
    pub top_banner_enabled: bool,
    #[serde(default = "default_true")]
    pub sidebar_enabled: bool,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

impl Default for MccHudConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            custom_bars_enabled: true,
            kill_feed_enabled: true,
            kill_banner_enabled: true,
            game_badge_enabled: true,
            top_banner_enabled: true,
            sidebar_enabled: true,
            extra: serde_json::Map::new(),
        }
    }
}

impl MccHudConfig {
    pub fn config_path(mc_dir: &Path) -> PathBuf {
        mc_dir.join("config").join("mcc_hud.json")
    }

    pub fn load(mc_dir: &Path) -> Self {
        let path = Self::config_path(mc_dir);
        let Ok(raw) = fs::read_to_string(&path) else {
            return Self::default();
        };
        serde_json::from_str::<Self>(&raw).unwrap_or_default()
    }

    pub fn save(&self, mc_dir: &Path) -> Result<()> {
        let path = Self::config_path(mc_dir);
        let raw = serde_json::to_string_pretty(self)?;
        atomic_write_text(&path, &raw)
            .map_err(|e| ProviderError::Tournament(format!("Failed to save mcc_hud.json: {e}")))?;
        Ok(())
    }
}

#[derive(Debug, Clone)]
struct ResolvedContentTarget {
    entry_id: String,
    name: String,
    file_name: String,
    required: bool,
    expected_size: u64,
    expected_sha256: Option<String>,
    expected_sha1: Option<String>,
    url: String,
    mirrors: Vec<String>,
}

pub struct TournamentService;

impl TournamentService {
    pub fn manifest_cache_path(paths: &LauncherPaths) -> PathBuf {
        paths.cache_root.join(MANIFEST_CACHE_REL)
    }

    pub fn classify_remote_source_label(url: &str) -> String {
        let lower = url.to_ascii_lowercase();
        if lower.contains("mcw-download.pages.dev") {
            "Cloudflare CDN".to_string()
        } else if lower.contains("githubusercontent.com") || lower.contains("github.com") {
            "GitHub Fallback".to_string()
        } else {
            "Custom URL".to_string()
        }
    }

    pub fn validate_manifest(manifest: &TournamentManifest, is_remote: bool) -> Result<()> {
        if manifest.schema_version != TOURNAMENT_SCHEMA_VERSION {
            return Err(ProviderError::Tournament(format!(
                "Unsupported tournament manifest schemaVersion {} (expected {TOURNAMENT_SCHEMA_VERSION})",
                manifest.schema_version
            )));
        }
        if manifest.pack_version.trim().is_empty() {
            return Err(ProviderError::Tournament(
                "Manifest is missing packVersion".to_string(),
            ));
        }
        if manifest.minecraft.trim().is_empty() {
            return Err(ProviderError::Tournament(
                "Manifest is missing minecraft version".to_string(),
            ));
        }
        if manifest.fabric_loader.trim().is_empty() {
            return Err(ProviderError::Tournament(
                "Manifest is missing fabricLoader version".to_string(),
            ));
        }
        if !manifest.instance_id.trim().is_empty()
            && !is_safe_single_name(manifest.instance_id.trim())
        {
            return Err(ProviderError::Tournament(format!(
                "Invalid instanceId '{}'",
                manifest.instance_id
            )));
        }

        for entry in manifest.mods.iter().chain(manifest.resource_packs.iter()) {
            validate_content_entry(entry, is_remote)?;
        }

        for cfg in &manifest.default_configs {
            if !is_safe_relative_path(&cfg.path) {
                return Err(ProviderError::Tournament(format!(
                    "Unsafe defaultConfigs path '{}'",
                    cfg.path
                )));
            }
        }

        Ok(())
    }

    pub async fn load_manifest(
        paths: &LauncherPaths,
        client: &DownloadClient,
        source: &TournamentManifestSource,
    ) -> Result<LoadedTournamentManifest> {
        match source {
            TournamentManifestSource::LocalFile(path) => {
                let raw = fs::read_to_string(path).map_err(|e| {
                    ProviderError::Tournament(format!(
                        "Failed to read local manifest '{}': {e}",
                        path.display()
                    ))
                })?;
                let manifest: TournamentManifest = serde_json::from_str(&raw).map_err(|e| {
                    ProviderError::Tournament(format!(
                        "Invalid JSON in local manifest '{}': {e}",
                        path.display()
                    ))
                })?;
                Self::validate_manifest(&manifest, false)?;
                let base_dir = path.parent().map(Path::to_path_buf);
                Ok(LoadedTournamentManifest {
                    manifest,
                    source_label: "Local File".to_string(),
                    resolved_url: Some(path.display().to_string()),
                    from_offline_cache: false,
                    local_base_dir: base_dir,
                })
            }
            TournamentManifestSource::RemoteUrls { urls } => {
                let clean_urls: Vec<String> = urls
                    .iter()
                    .map(|u| u.trim().to_string())
                    .filter(|u| !u.is_empty())
                    .collect();
                if clean_urls.is_empty() {
                    return Err(ProviderError::Tournament(
                        "No tournament manifest URLs configured".to_string(),
                    ));
                }
                for url in &clean_urls {
                    if !is_https_url(url) {
                        return Err(ProviderError::Tournament(format!(
                            "Remote tournament manifest URL must use https://: '{url}'"
                        )));
                    }
                }

                let mut errors = Vec::new();
                let cache_path = Self::manifest_cache_path(paths);
                for url in &clean_urls {
                    let resp = client
                        .http()
                        .get(url)
                        .timeout(MANIFEST_TIMEOUT)
                        .header(reqwest::header::CACHE_CONTROL, "no-cache")
                        .send()
                        .await;
                    match resp {
                        Ok(r) if r.status().is_success() => match r.text().await {
                            Ok(body) => match serde_json::from_str::<TournamentManifest>(&body) {
                                Ok(manifest) => {
                                    if let Err(err) = Self::validate_manifest(&manifest, true) {
                                        errors.push(format!("{url}: {err}"));
                                        continue;
                                    }
                                    let _ = atomic_write_text(&cache_path, &body);
                                    return Ok(LoadedTournamentManifest {
                                        manifest,
                                        source_label: Self::classify_remote_source_label(url),
                                        resolved_url: Some(url.clone()),
                                        from_offline_cache: false,
                                        local_base_dir: None,
                                    });
                                }
                                Err(e) => errors.push(format!("{url}: invalid JSON ({e})")),
                            },
                            Err(e) => errors.push(format!("{url}: failed reading body ({e})")),
                        },
                        Ok(r) => errors.push(format!("{url}: HTTP {}", r.status())),
                        Err(e) => errors.push(format!("{url}: {e}")),
                    }
                }

                // Tier 3: offline cache fallback
                if let Ok(cached_raw) = fs::read_to_string(&cache_path) {
                    if let Ok(manifest) = serde_json::from_str::<TournamentManifest>(&cached_raw) {
                        if Self::validate_manifest(&manifest, true).is_ok() {
                            return Ok(LoadedTournamentManifest {
                                manifest,
                                source_label: "Offline Cache".to_string(),
                                resolved_url: clean_urls.first().cloned(),
                                from_offline_cache: true,
                                local_base_dir: None,
                            });
                        }
                    }
                }

                Err(ProviderError::Tournament(format!(
                    "Unable to load tournament manifest ({})",
                    errors.join(" | ")
                )))
            }
        }
    }

    pub fn inspect_local_status(
        paths: &LauncherPaths,
        manifest: &TournamentManifest,
        options: &TournamentSyncOptions,
    ) -> TournamentLocalStatus {
        let inst_id = manifest.effective_instance_id();
        let inst_json = paths.instance_json(&inst_id);
        let mc_dir = paths.minecraft_dir(&inst_id);
        if !inst_json.is_file() {
            return TournamentLocalStatus {
                instance_exists: false,
                instance_id: inst_id,
                ..Default::default()
            };
        }

        let sync_state = load_sync_state(&mc_dir);
        let mods_dir = mc_dir.join("mods");
        let packs_dir = mc_dir.join("resourcepacks");
        let installed_mod_files = list_dir_files_by_ext(&mods_dir, ".jar");
        let installed_pack_files = list_dir_files_by_ext(&packs_dir, ".zip");

        let (mod_missing, mod_outdated, mod_prune) = inspect_section(
            &mods_dir,
            &manifest.mods,
            &options.enabled_optional_mods,
            &manifest.removed_mods,
            &installed_mod_files,
        );
        let (pack_missing, pack_outdated, pack_prune) = inspect_section(
            &packs_dir,
            &manifest.resource_packs,
            &options.enabled_optional_packs,
            &manifest.removed_resource_packs,
            &installed_pack_files,
        );

        TournamentLocalStatus {
            instance_exists: true,
            instance_id: inst_id,
            installed_pack_version: sync_state
                .as_ref()
                .map(|s| s.pack_version.clone())
                .filter(|v| !v.is_empty()),
            last_synced_at: sync_state
                .as_ref()
                .map(|s| s.synced_at.clone())
                .filter(|v| !v.is_empty()),
            missing_count: mod_missing + pack_missing,
            outdated_count: mod_outdated + pack_outdated,
            prune_count: mod_prune + pack_prune,
            installed_mod_files,
            installed_pack_files,
        }
    }

    pub async fn sync_instance(
        paths: &LauncherPaths,
        client: &DownloadClient,
        loaded: &LoadedTournamentManifest,
        options: &TournamentSyncOptions,
        progress_cb: &(dyn Fn(String, u64, u64) + Send + Sync),
    ) -> Result<TournamentSyncReport> {
        let manifest = &loaded.manifest;
        let is_remote = loaded.local_base_dir.is_none();
        Self::validate_manifest(manifest, is_remote)?;

        let inst_id = manifest.effective_instance_id();
        let inst_name = manifest.effective_instance_name();
        let store = InstanceStore::new(paths);
        let was_existing = paths.instance_json(&inst_id).is_file();

        let (mut inst, mut settings) = store
            .ensure_instance(&inst_id, &manifest.minecraft)
            .map_err(|e| ProviderError::Tournament(format!("Instance init failed: {e}")))?;

        inst.name = inst_name;
        inst.version_id = manifest.minecraft.clone();
        inst.mod_loader = ModLoader {
            name: "fabric".to_string(),
            version: manifest.fabric_loader.clone(),
        };
        if inst.group.trim().is_empty() {
            inst.group = "Tournament".to_string();
        }
        if !inst
            .tags
            .iter()
            .any(|t| t.eq_ignore_ascii_case(TOURNAMENT_TAG))
        {
            inst.tags.push(TOURNAMENT_TAG.to_string());
        }
        store
            .save_instance(&inst)
            .map_err(|e| ProviderError::Tournament(format!("Failed to save instance: {e}")))?;

        if !was_existing {
            let rec_ram = manifest.recommended_ram_mb.max(2048);
            settings.min_memory = 2048.min(rec_ram);
            settings.max_memory = rec_ram;
            settings.disable_launch_checking = Some(true);
            settings.disable_mod_repair_and_updates = Some(true);
            store
                .save_settings(&inst_id, &settings)
                .map_err(|e| ProviderError::Tournament(format!("Failed to save settings: {e}")))?;
        }

        let mc_dir = paths.minecraft_dir(&inst_id);
        let mods_dir = mc_dir.join("mods");
        let packs_dir = mc_dir.join("resourcepacks");
        fs::create_dir_all(&mods_dir)?;
        fs::create_dir_all(&packs_dir)?;

        let modrinth = ModrinthClient::with_client(client.http().clone(), None);
        let mod_targets = resolve_section_targets(
            &modrinth,
            &manifest.mods,
            &options.enabled_optional_mods,
            Some("fabric"),
            &manifest.minecraft,
            is_remote,
        )
        .await?;
        let pack_targets = resolve_section_targets(
            &modrinth,
            &manifest.resource_packs,
            &options.enabled_optional_packs,
            None,
            &manifest.minecraft,
            is_remote,
        )
        .await?;

        let total_items = (mod_targets.len() + pack_targets.len()).max(1) as u64;
        let mut completed = 0u64;
        let mut downloaded = 0usize;
        let mut verified = 0usize;
        let mut pruned = 0usize;

        pruned += prune_directory(
            &mods_dir,
            ".jar",
            &manifest.removed_mods,
            &manifest.mods,
            &mod_targets,
        );
        pruned += prune_directory(
            &packs_dir,
            ".zip",
            &manifest.removed_resource_packs,
            &manifest.resource_packs,
            &pack_targets,
        );

        let mut managed_mod_files = Vec::new();
        for target in &mod_targets {
            progress_cb(
                format!("Syncing mod: {} ({})...", target.name, target.file_name),
                completed,
                total_items,
            );
            let did_download =
                sync_single_file(client, &mods_dir, target, loaded.local_base_dir.as_deref())
                    .await?;
            if did_download {
                downloaded += 1;
            } else {
                verified += 1;
            }
            managed_mod_files.push(target.file_name.clone());
            completed += 1;
        }

        let mut managed_pack_files = Vec::new();
        for target in &pack_targets {
            progress_cb(
                format!(
                    "Syncing resource pack: {} ({})...",
                    target.name, target.file_name
                ),
                completed,
                total_items,
            );
            let did_download =
                sync_single_file(client, &packs_dir, target, loaded.local_base_dir.as_deref())
                    .await?;
            if did_download {
                downloaded += 1;
            } else {
                verified += 1;
            }
            managed_pack_files.push(target.file_name.clone());
            completed += 1;
        }

        let mut configs_written = 0usize;
        for cfg in &manifest.default_configs {
            let rel = Path::new(&cfg.path);
            let dest = mc_dir.join(rel);
            if cfg.overwrite || !dest.exists() {
                let raw = serde_json::to_string_pretty(&cfg.content)?;
                atomic_write_text(&dest, &raw).map_err(|e| {
                    ProviderError::Tournament(format!("Failed writing config '{}': {e}", cfg.path))
                })?;
                configs_written += 1;
            }
        }

        let state = TournamentSyncState {
            pack_version: manifest.pack_version.clone(),
            synced_at: unix_timestamp_string(),
            source_label: loaded.source_label.clone(),
            managed_mod_files,
            managed_pack_files,
        };
        let state_raw = serde_json::to_string_pretty(&state)?;
        atomic_write_text(&mc_dir.join(SYNC_STATE_FILE), &state_raw)
            .map_err(|e| ProviderError::Tournament(format!("Failed writing sync state: {e}")))?;

        progress_cb(
            format!("Tournament client v{} ready.", manifest.pack_version),
            total_items,
            total_items,
        );

        Ok(TournamentSyncReport {
            instance_id: inst_id,
            pack_version: manifest.pack_version.clone(),
            downloaded,
            verified,
            pruned,
            configs_written,
        })
    }

    pub fn ensure_vanilla_fallback_instance(
        paths: &LauncherPaths,
        manifest: &TournamentManifest,
    ) -> Result<String> {
        let van_id = manifest.vanilla_fallback_instance_id();
        let store = InstanceStore::new(paths);
        let was_existing = paths.instance_json(&van_id).is_file();
        let (mut inst, mut settings) = store
            .ensure_instance(&van_id, &manifest.minecraft)
            .map_err(|e| ProviderError::Tournament(format!("Vanilla fallback init failed: {e}")))?;

        inst.name = format!("{} (Vanilla)", manifest.effective_instance_name());
        inst.version_id = manifest.minecraft.clone();
        inst.mod_loader = ModLoader::vanilla();
        if inst.group.trim().is_empty() {
            inst.group = "Tournament".to_string();
        }
        for tag in [TOURNAMENT_TAG, VANILLA_FALLBACK_TAG] {
            if !inst.tags.iter().any(|t| t.eq_ignore_ascii_case(tag)) {
                inst.tags.push(tag.to_string());
            }
        }
        store.save_instance(&inst).map_err(|e| {
            ProviderError::Tournament(format!("Failed to save vanilla instance: {e}"))
        })?;

        if !was_existing {
            let rec_ram = manifest.recommended_ram_mb.max(2048);
            settings.min_memory = 2048.min(rec_ram);
            settings.max_memory = rec_ram;
            store.save_settings(&van_id, &settings).map_err(|e| {
                ProviderError::Tournament(format!("Failed to save vanilla settings: {e}"))
            })?;
        }

        Ok(van_id)
    }

    pub fn reconcile_retired_instances(
        paths: &LauncherPaths,
        loaded: &LoadedTournamentManifest,
        busy_instance_ids: &HashSet<String>,
        now_unix: u64,
    ) -> Result<TournamentRetirementReport> {
        // Offline cache must never start, expire, or cancel retirement countdowns.
        if loaded.from_offline_cache {
            return Ok(TournamentRetirementReport::default());
        }

        let store = InstanceStore::new(paths);
        let active_ids: HashSet<String> = [
            loaded.manifest.effective_instance_id(),
            loaded.manifest.vanilla_fallback_instance_id(),
        ]
        .into_iter()
        .collect();

        let state_path = paths.cache_root.join(RETIREMENT_STATE_REL);
        let mut state: BTreeMap<String, u64> = fs::read_to_string(&state_path)
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default();
        let initial_state = state.clone();

        let tournament_instances: Vec<_> = store
            .list_instances()
            .map_err(|e| ProviderError::Tournament(format!("Failed listing instances: {e}")))?
            .into_iter()
            .filter(|inst| {
                inst.tags
                    .iter()
                    .any(|t| t.eq_ignore_ascii_case(TOURNAMENT_TAG))
            })
            .collect();
        let present_ids: HashSet<&str> = tournament_instances
            .iter()
            .map(|i| i.instance_id.as_str())
            .collect();
        state.retain(|id, _| present_ids.contains(id.as_str()));

        let mut report = TournamentRetirementReport::default();
        for inst in tournament_instances {
            if active_ids.contains(&inst.instance_id) {
                state.remove(&inst.instance_id);
                continue;
            }
            let retired_since = *state.entry(inst.instance_id.clone()).or_insert(now_unix);
            let delete_at = retired_since.saturating_add(TOURNAMENT_RETIREMENT_GRACE_SECS);
            if now_unix >= delete_at {
                if busy_instance_ids.contains(&inst.instance_id) {
                    report.deferred_busy.push(inst.instance_id.clone());
                    report.pending.push(RetiredTournamentInstance {
                        instance_id: inst.instance_id,
                        instance_name: inst.name,
                        retired_since_unix: retired_since,
                        delete_at_unix: delete_at,
                        remaining_secs: 0,
                    });
                } else {
                    store.delete_instance(&inst.instance_id).map_err(|e| {
                        ProviderError::Tournament(format!(
                            "Failed auto-deleting retired tournament instance '{}': {e}",
                            inst.instance_id
                        ))
                    })?;
                    state.remove(&inst.instance_id);
                    report.auto_deleted.push(inst.instance_id);
                }
            } else {
                report.pending.push(RetiredTournamentInstance {
                    instance_id: inst.instance_id,
                    instance_name: inst.name,
                    retired_since_unix: retired_since,
                    delete_at_unix: delete_at,
                    remaining_secs: delete_at.saturating_sub(now_unix),
                });
            }
        }

        if state != initial_state {
            let raw = serde_json::to_string_pretty(&state)?;
            atomic_write_text(&state_path, &raw).map_err(|e| {
                ProviderError::Tournament(format!("Failed saving retirement state: {e}"))
            })?;
        }
        Ok(report)
    }

    pub fn keep_retired_instance(paths: &LauncherPaths, instance_id: &str) -> Result<()> {
        let store = InstanceStore::new(paths);
        let mut inst = store.load_instance(instance_id).map_err(|e| {
            ProviderError::Tournament(format!("Failed loading instance '{instance_id}': {e}"))
        })?;
        inst.tags.retain(|t| {
            !t.eq_ignore_ascii_case(TOURNAMENT_TAG) && !t.eq_ignore_ascii_case(VANILLA_FALLBACK_TAG)
        });
        if inst.group.trim().eq_ignore_ascii_case("Tournament") {
            inst.group.clear();
        }
        store.save_instance(&inst).map_err(|e| {
            ProviderError::Tournament(format!("Failed saving kept instance '{instance_id}': {e}"))
        })?;
        let sync_state = paths.minecraft_dir(instance_id).join(SYNC_STATE_FILE);
        if sync_state.is_file() {
            let _ = fs::remove_file(sync_state);
        }
        Self::clear_retirement_entry(paths, instance_id)
    }

    pub fn clear_retirement_entry(paths: &LauncherPaths, instance_id: &str) -> Result<()> {
        let state_path = paths.cache_root.join(RETIREMENT_STATE_REL);
        let Ok(raw) = fs::read_to_string(&state_path) else {
            return Ok(());
        };
        let mut state: BTreeMap<String, u64> = serde_json::from_str(&raw).unwrap_or_default();
        if state.remove(instance_id).is_some() {
            let updated = serde_json::to_string_pretty(&state)?;
            atomic_write_text(&state_path, &updated).map_err(|e| {
                ProviderError::Tournament(format!("Failed saving retirement state: {e}"))
            })?;
        }
        Ok(())
    }
}

fn validate_content_entry(entry: &TournamentContentEntry, is_remote: bool) -> Result<()> {
    if entry.id.trim().is_empty() {
        return Err(ProviderError::Tournament(
            "Manifest content entry is missing id".to_string(),
        ));
    }
    if !entry.file_name.trim().is_empty() && !is_safe_single_name(entry.file_name.trim()) {
        return Err(ProviderError::Tournament(format!(
            "Unsafe fileName '{}' in entry '{}'",
            entry.file_name, entry.id
        )));
    }
    let has_url = !entry.url.trim().is_empty();
    let has_modrinth = entry
        .modrinth_project
        .as_deref()
        .is_some_and(|s| !s.trim().is_empty());
    if !has_url && !has_modrinth {
        return Err(ProviderError::Tournament(format!(
            "Entry '{}' must specify either 'url' or 'modrinthProject'",
            entry.id
        )));
    }
    if is_remote {
        if has_url && !is_https_url(entry.url.trim()) {
            return Err(ProviderError::Tournament(format!(
                "Remote entry '{}' url must use https://: '{}'",
                entry.id, entry.url
            )));
        }
        for mirror in &entry.mirrors {
            let m = mirror.trim();
            if !m.is_empty() && !is_https_url(m) {
                return Err(ProviderError::Tournament(format!(
                    "Remote entry '{}' mirror must use https://: '{m}'",
                    entry.id
                )));
            }
        }
    }
    if !entry.sha256.trim().is_empty() {
        let h = entry.sha256.trim();
        if h.len() != 64 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(ProviderError::Tournament(format!(
                "Invalid SHA-256 checksum for entry '{}': '{h}'",
                entry.id
            )));
        }
    }
    Ok(())
}

async fn resolve_section_targets(
    modrinth: &ModrinthClient,
    entries: &[TournamentContentEntry],
    enabled_optionals: &HashSet<String>,
    loader: Option<&str>,
    mc_version: &str,
    is_remote: bool,
) -> Result<Vec<ResolvedContentTarget>> {
    let mut out = Vec::new();
    for entry in entries {
        if !entry.required && !enabled_optionals.contains(&entry.id) {
            continue;
        }
        let target = if !entry.url.trim().is_empty() {
            if entry.file_name.trim().is_empty() {
                return Err(ProviderError::Tournament(format!(
                    "Entry '{}' with direct url must specify fileName",
                    entry.id
                )));
            }
            let sha256 = {
                let s = entry.sha256.trim().to_ascii_lowercase();
                (!s.is_empty()).then_some(s)
            };
            ResolvedContentTarget {
                entry_id: entry.id.clone(),
                name: entry.name.clone(),
                file_name: entry.file_name.trim().to_string(),
                required: entry.required,
                expected_size: entry.size,
                expected_sha256: sha256,
                expected_sha1: None,
                url: entry.url.trim().to_string(),
                mirrors: entry
                    .mirrors
                    .iter()
                    .map(|m| m.trim().to_string())
                    .filter(|m| !m.is_empty())
                    .collect(),
            }
        } else {
            let slug = entry
                .modrinth_project
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| {
                    ProviderError::Tournament(format!(
                        "Entry '{}' is missing download source",
                        entry.id
                    ))
                })?;
            let versions = modrinth
                .list_versions(slug, loader, Some(mc_version))
                .await
                .map_err(|e| {
                    ProviderError::Tournament(format!(
                        "Failed resolving Modrinth project '{slug}' for MC {mc_version}: {e}"
                    ))
                })?;
            let wanted_ver = entry.version.trim();
            let chosen = if !wanted_ver.is_empty() {
                versions
                    .iter()
                    .find(|v| v.version_number == wanted_ver)
                    .or_else(|| versions.iter().find(|v| v.version_type == "release"))
                    .or_else(|| versions.first())
            } else {
                versions
                    .iter()
                    .find(|v| v.version_type == "release")
                    .or_else(|| versions.first())
            }
            .ok_or_else(|| ProviderError::NoCompatibleVersion {
                project: slug.to_string(),
                game_version: mc_version.to_string(),
                loader: loader.unwrap_or("resourcepack").to_string(),
            })?;
            let primary = chosen.primary_file().ok_or_else(|| {
                ProviderError::Tournament(format!("Modrinth version '{}' has no files", chosen.id))
            })?;
            if is_remote && !is_https_url(&primary.url) {
                return Err(ProviderError::Tournament(format!(
                    "Resolved Modrinth URL for '{slug}' is not https://"
                )));
            }
            let file_name = if !entry.file_name.trim().is_empty() {
                entry.file_name.trim().to_string()
            } else {
                primary.filename.trim().to_string()
            };
            if !is_safe_single_name(&file_name) {
                return Err(ProviderError::Tournament(format!(
                    "Unsafe Modrinth filename '{file_name}' for '{slug}'"
                )));
            }
            let sha1 = primary
                .hashes
                .get("sha1")
                .map(|h| h.trim().to_ascii_lowercase())
                .filter(|h| !h.is_empty());
            let sha256 = {
                let s = entry.sha256.trim().to_ascii_lowercase();
                (!s.is_empty()).then_some(s)
            };
            ResolvedContentTarget {
                entry_id: entry.id.clone(),
                name: entry.name.clone(),
                file_name,
                required: entry.required,
                expected_size: if entry.size > 0 {
                    entry.size
                } else {
                    primary.size
                },
                expected_sha256: sha256,
                expected_sha1: sha1,
                url: primary.url.clone(),
                mirrors: entry
                    .mirrors
                    .iter()
                    .map(|m| m.trim().to_string())
                    .filter(|m| !m.is_empty())
                    .collect(),
            }
        };
        out.push(target);
    }
    Ok(out)
}

async fn sync_single_file(
    client: &DownloadClient,
    dest_dir: &Path,
    target: &ResolvedContentTarget,
    local_base_dir: Option<&Path>,
) -> Result<bool> {
    let dest_path = dest_dir.join(&target.file_name);
    if dest_path.is_file() && verify_existing_file(&dest_path, target) {
        return Ok(false);
    }

    let tmp_path = dest_dir.join(format!("{}.tmp", target.file_name));
    let outcome = async {
        if let Some(base_dir) = local_base_dir {
            if !is_https_url(&target.url) {
                let src = base_dir.join(&target.url);
                copy_and_hash_sha256(&src, &tmp_path, target)?;
                return Ok(());
            }
        }

        let mut req = DownloadRequest::new(&target.url, &tmp_path)
            .with_size(target.expected_size)
            .with_sha1(target.expected_sha1.clone());
        req.mirrors = target.mirrors.clone();
        client.download_file(&req).await?;

        if target.expected_size > 0 {
            let actual_size = fs::metadata(&tmp_path)?.len();
            if actual_size != target.expected_size {
                return Err(ProviderError::Tournament(format!(
                    "Size mismatch for '{}': expected {} bytes, got {}",
                    target.file_name, target.expected_size, actual_size
                )));
            }
        }
        if let Some(expected) = &target.expected_sha256 {
            let actual = sha256_file(&tmp_path)?;
            if &actual != expected {
                return Err(ProviderError::Tournament(format!(
                    "SHA-256 mismatch for '{}': expected {expected}, got {actual}",
                    target.file_name
                )));
            }
        }
        Ok(())
    }
    .await;

    if let Err(err) = outcome {
        let _ = fs::remove_file(&tmp_path);
        if target.required {
            return Err(err);
        }
        tracing::warn!(
            "Skipping optional tournament entry '{}' ({}): {err}",
            target.entry_id,
            target.file_name
        );
        return Ok(false);
    }

    replace_file_atomic(&tmp_path, &dest_path).map_err(|e| {
        let _ = fs::remove_file(&tmp_path);
        ProviderError::Tournament(format!(
            "Failed moving '{}' into place: {e}",
            target.file_name
        ))
    })?;
    Ok(true)
}

fn verify_existing_file(path: &Path, target: &ResolvedContentTarget) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    if target.expected_size > 0 && meta.len() != target.expected_size {
        return false;
    }
    if let Some(expected) = &target.expected_sha256 {
        return sha256_file(path).is_ok_and(|actual| &actual == expected);
    }
    // For Modrinth-resolved files without explicit SHA-256, trust exact size match if present.
    target.expected_size > 0 || target.expected_sha1.is_none()
}

fn copy_and_hash_sha256(src: &Path, tmp_dest: &Path, target: &ResolvedContentTarget) -> Result<()> {
    let mut reader = BufReader::with_capacity(HASH_BUF_BYTES, File::open(src)?);
    let mut writer = BufWriter::with_capacity(HASH_BUF_BYTES, File::create(tmp_dest)?);
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        writer.write_all(&buf[..n])?;
        total += n as u64;
    }
    writer.flush()?;
    drop(writer);

    if target.expected_size > 0 && total != target.expected_size {
        return Err(ProviderError::Tournament(format!(
            "Local size mismatch for '{}': expected {} bytes, got {}",
            target.file_name, target.expected_size, total
        )));
    }
    if let Some(expected) = &target.expected_sha256 {
        let actual = format!("{:x}", hasher.finalize());
        if &actual != expected {
            return Err(ProviderError::Tournament(format!(
                "Local SHA-256 mismatch for '{}': expected {expected}, got {actual}",
                target.file_name
            )));
        }
    }
    Ok(())
}

fn replace_file_atomic(tmp_path: &Path, dest_path: &Path) -> std::io::Result<()> {
    if dest_path.exists() {
        fs::remove_file(dest_path)?;
    }
    fs::rename(tmp_path, dest_path)
}

fn prune_directory(
    dir: &Path,
    ext: &str,
    removed_prefixes: &[String],
    all_entries: &[TournamentContentEntry],
    active_targets: &[ResolvedContentTarget],
) -> usize {
    let Ok(rd) = fs::read_dir(dir) else {
        return 0;
    };
    let wanted_files: HashSet<&str> = active_targets
        .iter()
        .map(|t| t.file_name.as_str())
        .collect();
    let mut pruned = 0usize;
    for item in rd.flatten() {
        let path = item.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !name.to_ascii_lowercase().ends_with(ext) {
            continue;
        }
        if should_prune_file(name, removed_prefixes, all_entries, &wanted_files)
            && fs::remove_file(&path).is_ok()
        {
            pruned += 1;
        }
    }
    pruned
}

fn inspect_section(
    dir: &Path,
    all_entries: &[TournamentContentEntry],
    enabled_optionals: &HashSet<String>,
    removed_prefixes: &[String],
    installed_files: &HashSet<String>,
) -> (usize, usize, usize) {
    let mut missing = 0usize;
    let mut outdated = 0usize;
    let mut wanted_files = HashSet::new();

    for entry in all_entries {
        if !entry.required && !enabled_optionals.contains(&entry.id) {
            continue;
        }
        let fname = entry.file_name.trim();
        if fname.is_empty() {
            // Modrinth-resolved entry without pinned filename: match managed_prefix if available.
            if !entry.managed_prefix.is_empty() {
                if let Some(found) = installed_files
                    .iter()
                    .find(|n| n.starts_with(&entry.managed_prefix))
                {
                    wanted_files.insert(found.as_str());
                } else {
                    missing += 1;
                }
            } else {
                missing += 1;
            }
            continue;
        }
        wanted_files.insert(fname);
        let target = dir.join(fname);
        if !target.is_file() {
            missing += 1;
        } else if entry.size > 0 {
            let size = fs::metadata(&target).map(|m| m.len()).unwrap_or(0);
            if size != entry.size {
                outdated += 1;
            }
        }
    }

    let prune = installed_files
        .iter()
        .filter(|name| should_prune_file(name, removed_prefixes, all_entries, &wanted_files))
        .count();

    (missing, outdated, prune)
}

fn should_prune_file(
    file_name: &str,
    removed_prefixes: &[String],
    all_entries: &[TournamentContentEntry],
    wanted_files: &HashSet<&str>,
) -> bool {
    if wanted_files.contains(file_name) {
        return false;
    }
    if removed_prefixes
        .iter()
        .any(|prefix| !prefix.is_empty() && file_name.starts_with(prefix))
    {
        return true;
    }
    all_entries.iter().any(|entry| {
        (!entry.managed_prefix.is_empty() && file_name.starts_with(&entry.managed_prefix))
            || (!entry.file_name.trim().is_empty() && file_name == entry.file_name.trim())
    })
}

fn list_dir_files_by_ext(dir: &Path, ext: &str) -> HashSet<String> {
    let mut set = HashSet::new();
    let Ok(rd) = fs::read_dir(dir) else {
        return set;
    };
    for item in rd.flatten() {
        let path = item.path();
        if path.is_file() {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if name.to_ascii_lowercase().ends_with(ext) {
                    set.insert(name.to_string());
                }
            }
        }
    }
    set
}

fn load_sync_state(mc_dir: &Path) -> Option<TournamentSyncState> {
    let raw = fs::read_to_string(mc_dir.join(SYNC_STATE_FILE)).ok()?;
    serde_json::from_str(&raw).ok()
}

fn sha256_file(path: &Path) -> Result<String> {
    let mut reader = BufReader::with_capacity(HASH_BUF_BYTES, File::open(path)?);
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn is_https_url(url: &str) -> bool {
    url.to_ascii_lowercase().starts_with("https://")
}

fn is_safe_single_name(name: &str) -> bool {
    if name.is_empty() || name.contains('/') || name.contains('\\') || name == "." || name == ".." {
        return false;
    }
    let mut comps = Path::new(name).components();
    matches!(
        (comps.next(), comps.next()),
        (Some(Component::Normal(_)), None)
    )
}

fn is_safe_relative_path(path_str: &str) -> bool {
    let trimmed = path_str.trim();
    if trimmed.is_empty() || trimmed.contains('\\') {
        return false;
    }
    let path = Path::new(trimmed);
    if path.is_absolute() {
        return false;
    }
    let mut saw_any = false;
    for comp in path.components() {
        match comp {
            Component::Normal(_) => saw_any = true,
            _ => return false,
        }
    }
    saw_any
}

fn unix_timestamp_string() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs().to_string())
        .unwrap_or_else(|_| "0".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn sha256_hex(bytes: &[u8]) -> String {
        let mut h = Sha256::new();
        h.update(bytes);
        format!("{:x}", h.finalize())
    }

    fn sample_manifest_json() -> String {
        r#"{
          "schemaVersion": 1,
          "packVersion": "1.0.0",
          "eventName": "The MCW '26: MC Championship SS1",
          "minecraft": "26.4.1",
          "fabricLoader": "0.20.1",
          "javaMajor": 25,
          "server": {
            "name": "The MCW '26 - MC Championship",
            "host": "ABCD",
            "port": 25565,
            "autoConnect": true
          },
          "mods": [
            {
              "id": "mcc_hud",
              "name": "MC Championship HUD",
              "fileName": "mc-championship-hud-1.0.0.jar",
              "version": "1.0.0",
              "required": true,
              "managedPrefix": "mc-championship-hud-",
              "size": 73847,
              "sha256": "a21596fe4218dc705cfd6f0af2d5dae7d648b64ac6f4cc205d2a4cf1a464bdfa",
              "url": "https://mcw-download.pages.dev/tournament/files/mc-championship-hud-1.0.0.jar",
              "mirrors": [
                "https://raw.githubusercontent.com/mahiru7229/mcw-download/main/public/tournament/files/mc-championship-hud-1.0.0.jar"
              ]
            },
            {
              "id": "fabric-api",
              "name": "Fabric API",
              "fileName": "fabric-api-0.170.0+26.4.1.jar",
              "version": "0.170.0+26.4.1",
              "required": true,
              "managedPrefix": "fabric-api-",
              "modrinthProject": "fabric-api"
            }
          ],
          "removedMods": ["mc-championship-hud-0."],
          "defaultConfigs": [
            {
              "path": "config/mcc_hud.json",
              "overwrite": false,
              "content": { "enabled": true, "sidebarEnabled": true }
            }
          ],
          "clientOnlyHints": { "keyToggleHud": "H", "vanillaCompatible": true }
        }"#
        .to_string()
    }

    #[test]
    fn parses_wiki_spec_manifest_and_validates_remote() {
        let m: TournamentManifest = serde_json::from_str(&sample_manifest_json()).unwrap();
        TournamentService::validate_manifest(&m, true).unwrap();
        assert_eq!(m.effective_instance_id(), "mcc-championship");
        assert!(m.has_mcc_hud_mod());
        assert_eq!(m.java_major, 25);
        assert_eq!(m.vanilla_fallback_instance_id(), "mcc-championship-vanilla");
    }

    #[test]
    fn rejects_bad_schema_traversal_and_http_urls() {
        let mut m: TournamentManifest = serde_json::from_str(&sample_manifest_json()).unwrap();
        m.schema_version = 2;
        assert!(TournamentService::validate_manifest(&m, true).is_err());

        m.schema_version = 1;
        m.mods[0].file_name = "../evil.jar".to_string();
        assert!(TournamentService::validate_manifest(&m, false).is_err());

        m.mods[0].file_name = "mc-championship-hud-1.0.0.jar".to_string();
        m.default_configs[0].path = "../escape.json".to_string();
        assert!(TournamentService::validate_manifest(&m, false).is_err());

        m.default_configs[0].path = "config/mcc_hud.json".to_string();
        m.mods[0].url = "http://insecure.example.com/mod.jar".to_string();
        assert!(TournamentService::validate_manifest(&m, true).is_err());
    }

    #[test]
    fn mcc_hud_config_roundtrip_preserves_unknown_keys() {
        let tmp = TempDir::new().unwrap();
        let cfg_path = MccHudConfig::config_path(tmp.path());
        fs::create_dir_all(cfg_path.parent().unwrap()).unwrap();
        fs::write(
            &cfg_path,
            r#"{"enabled":true,"customBarsEnabled":false,"futureFlag":"keep-me"}"#,
        )
        .unwrap();

        let mut cfg = MccHudConfig::load(tmp.path());
        assert!(cfg.enabled);
        assert!(!cfg.custom_bars_enabled);
        cfg.sidebar_enabled = false;
        cfg.save(tmp.path()).unwrap();

        let reloaded = MccHudConfig::load(tmp.path());
        assert!(!reloaded.sidebar_enabled);
        assert_eq!(
            reloaded.extra.get("futureFlag").and_then(|v| v.as_str()),
            Some("keep-me")
        );
    }

    #[tokio::test]
    async fn local_sync_installs_skips_prunes_and_preserves_configs() {
        let tmp = TempDir::new().unwrap();
        let paths = LauncherPaths::portable(tmp.path().join("launcher"));
        paths.initialize().unwrap();

        let dist_dir = tmp.path().join("dist");
        fs::create_dir_all(&dist_dir).unwrap();
        let hud_bytes = b"hud-mod-v1";
        let opt_bytes = b"opt-mod-v1";
        let rp_bytes = b"resource-pack-v1";
        fs::write(dist_dir.join("mc-championship-hud-1.0.0.jar"), hud_bytes).unwrap();
        fs::write(dist_dir.join("extra-opt-1.0.0.jar"), opt_bytes).unwrap();
        fs::write(dist_dir.join("mcc-rp-1.0.0.zip"), rp_bytes).unwrap();

        let manifest = TournamentManifest {
            schema_version: 1,
            pack_version: "1.0.0".to_string(),
            event_name: "MCW Test Cup".to_string(),
            subtitle: String::new(),
            updated_at: String::new(),
            instance_id: "mcc-test".to_string(),
            instance_name: "MCW Test".to_string(),
            minecraft: "26.4.1".to_string(),
            fabric_loader: "0.20.1".to_string(),
            java_major: 25,
            recommended_ram_mb: 4096,
            server: None,
            mods: vec![
                TournamentContentEntry {
                    id: "mcc_hud".to_string(),
                    name: "HUD".to_string(),
                    description: String::new(),
                    file_name: "mc-championship-hud-1.0.0.jar".to_string(),
                    version: "1.0.0".to_string(),
                    required: true,
                    default_enabled: true,
                    managed_prefix: "mc-championship-hud-".to_string(),
                    size: hud_bytes.len() as u64,
                    sha256: sha256_hex(hud_bytes),
                    url: "mc-championship-hud-1.0.0.jar".to_string(),
                    mirrors: Vec::new(),
                    modrinth_project: None,
                },
                TournamentContentEntry {
                    id: "extra".to_string(),
                    name: "Extra".to_string(),
                    description: String::new(),
                    file_name: "extra-opt-1.0.0.jar".to_string(),
                    version: "1.0.0".to_string(),
                    required: false,
                    default_enabled: false,
                    managed_prefix: "extra-opt-".to_string(),
                    size: opt_bytes.len() as u64,
                    sha256: sha256_hex(opt_bytes),
                    url: "extra-opt-1.0.0.jar".to_string(),
                    mirrors: Vec::new(),
                    modrinth_project: None,
                },
            ],
            resource_packs: vec![TournamentContentEntry {
                id: "mcc_rp".to_string(),
                name: "MCC RP".to_string(),
                description: String::new(),
                file_name: "mcc-rp-1.0.0.zip".to_string(),
                version: "1.0.0".to_string(),
                required: false,
                default_enabled: true,
                managed_prefix: "mcc-rp-".to_string(),
                size: rp_bytes.len() as u64,
                sha256: sha256_hex(rp_bytes),
                url: "mcc-rp-1.0.0.zip".to_string(),
                mirrors: Vec::new(),
                modrinth_project: None,
            }],
            removed_mods: vec!["legacy-mod-".to_string()],
            removed_resource_packs: Vec::new(),
            default_configs: vec![TournamentDefaultConfig {
                path: "config/mcc_hud.json".to_string(),
                overwrite: false,
                content: serde_json::json!({"enabled": true, "sidebarEnabled": true}),
            }],
            client_only_hints: TournamentClientHints::default(),
        };

        let manifest_path = dist_dir.join("manifest.json");
        fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();
        let client = DownloadClient::new().unwrap();
        let loaded = TournamentService::load_manifest(
            &paths,
            &client,
            &TournamentManifestSource::LocalFile(manifest_path),
        )
        .await
        .unwrap();

        // Seed stale files to verify pruning
        let mc_dir = paths.minecraft_dir("mcc-test");
        fs::create_dir_all(mc_dir.join("mods")).unwrap();
        fs::write(mc_dir.join("mods/mc-championship-hud-0.9.0.jar"), b"old").unwrap();
        fs::write(mc_dir.join("mods/legacy-mod-1.0.jar"), b"removed").unwrap();

        let mut opts = TournamentSyncOptions::default();
        opts.enabled_optional_mods.insert("extra".to_string());
        opts.enabled_optional_packs.insert("mcc_rp".to_string());

        let r1 = TournamentService::sync_instance(&paths, &client, &loaded, &opts, &|_, _, _| {})
            .await
            .unwrap();
        assert_eq!(r1.downloaded, 3);
        assert_eq!(r1.verified, 0);
        assert_eq!(r1.pruned, 2);
        assert_eq!(r1.configs_written, 1);
        assert!(!mc_dir.join("mods/mc-championship-hud-0.9.0.jar").exists());
        assert!(!mc_dir.join("mods/legacy-mod-1.0.jar").exists());

        // Customize HUD config and ensure second sync preserves it & skips all downloads
        let mut hud_cfg = MccHudConfig::load(&mc_dir);
        hud_cfg.kill_feed_enabled = false;
        hud_cfg.save(&mc_dir).unwrap();

        let r2 = TournamentService::sync_instance(&paths, &client, &loaded, &opts, &|_, _, _| {})
            .await
            .unwrap();
        assert_eq!(r2.downloaded, 0);
        assert_eq!(r2.verified, 3);
        assert_eq!(r2.configs_written, 0);
        assert!(!MccHudConfig::load(&mc_dir).kill_feed_enabled);

        // Disabling optional mod prunes it
        opts.enabled_optional_mods.remove("extra");
        let r3 = TournamentService::sync_instance(&paths, &client, &loaded, &opts, &|_, _, _| {})
            .await
            .unwrap();
        assert_eq!(r3.pruned, 1);
        assert!(!mc_dir.join("mods/extra-opt-1.0.0.jar").exists());

        // Vanilla fallback creates clean sibling instance
        let van_id =
            TournamentService::ensure_vanilla_fallback_instance(&paths, &loaded.manifest).unwrap();
        assert_eq!(van_id, "mcc-test-vanilla");
        assert!(paths.instance_json(&van_id).is_file());
    }

    #[tokio::test]
    async fn local_sync_rejects_sha256_mismatch_without_replacing_existing_file() {
        let tmp = TempDir::new().unwrap();
        let paths = LauncherPaths::portable(tmp.path().join("launcher"));
        paths.initialize().unwrap();
        let dist_dir = tmp.path().join("dist");
        fs::create_dir_all(&dist_dir).unwrap();
        fs::write(dist_dir.join("mc-championship-hud-1.0.0.jar"), b"tampered").unwrap();

        let manifest = TournamentManifest {
            schema_version: 1,
            pack_version: "1.0.0".to_string(),
            event_name: "Mismatch Test".to_string(),
            subtitle: String::new(),
            updated_at: String::new(),
            instance_id: "mcc-mismatch".to_string(),
            instance_name: "Mismatch".to_string(),
            minecraft: "26.4.1".to_string(),
            fabric_loader: "0.20.1".to_string(),
            java_major: 25,
            recommended_ram_mb: 4096,
            server: None,
            mods: vec![TournamentContentEntry {
                id: "mcc_hud".to_string(),
                name: "HUD".to_string(),
                description: String::new(),
                file_name: "mc-championship-hud-1.0.0.jar".to_string(),
                version: "1.0.0".to_string(),
                required: true,
                default_enabled: true,
                managed_prefix: "mc-championship-hud-".to_string(),
                size: 8,
                sha256: "0".repeat(64),
                url: "mc-championship-hud-1.0.0.jar".to_string(),
                mirrors: Vec::new(),
                modrinth_project: None,
            }],
            resource_packs: Vec::new(),
            removed_mods: Vec::new(),
            removed_resource_packs: Vec::new(),
            default_configs: Vec::new(),
            client_only_hints: TournamentClientHints::default(),
        };

        let manifest_path = dist_dir.join("manifest.json");
        fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();
        let client = DownloadClient::new().unwrap();
        let loaded = TournamentService::load_manifest(
            &paths,
            &client,
            &TournamentManifestSource::LocalFile(manifest_path),
        )
        .await
        .unwrap();

        let mc_dir = paths.minecraft_dir("mcc-mismatch");
        fs::create_dir_all(mc_dir.join("mods")).unwrap();
        let target = mc_dir.join("mods/mc-championship-hud-1.0.0.jar");
        fs::write(&target, b"original").unwrap();

        let err = TournamentService::sync_instance(
            &paths,
            &client,
            &loaded,
            &TournamentSyncOptions::default(),
            &|_, _, _| {},
        )
        .await
        .unwrap_err();
        assert!(err.to_string().to_lowercase().contains("sha-256"));
        assert_eq!(fs::read(&target).unwrap(), b"original");
    }

    fn loaded_manifest_for_test(
        instance_id: &str,
        from_offline_cache: bool,
    ) -> LoadedTournamentManifest {
        LoadedTournamentManifest {
            manifest: TournamentManifest {
                schema_version: 1,
                pack_version: "2.0.0".to_string(),
                event_name: "MCW Cup".to_string(),
                subtitle: String::new(),
                updated_at: String::new(),
                instance_id: instance_id.to_string(),
                instance_name: "MCW Cup".to_string(),
                minecraft: "1.21.4".to_string(),
                fabric_loader: "0.16.9".to_string(),
                java_major: 21,
                recommended_ram_mb: 4096,
                server: None,
                mods: Vec::new(),
                resource_packs: Vec::new(),
                removed_mods: Vec::new(),
                removed_resource_packs: Vec::new(),
                default_configs: Vec::new(),
                client_only_hints: TournamentClientHints::default(),
            },
            source_label: "test".to_string(),
            resolved_url: None,
            from_offline_cache,
            local_base_dir: None,
        }
    }

    fn seed_tournament_instance(paths: &LauncherPaths, id: &str) {
        let store = InstanceStore::new(paths);
        let (mut inst, _) = store.ensure_instance(id, "1.21.4").unwrap();
        inst.name = format!("Old {id}");
        inst.group = "Tournament".to_string();
        inst.tags = vec![TOURNAMENT_TAG.to_string()];
        store.save_instance(&inst).unwrap();
    }

    #[test]
    fn reconcile_skips_when_offline_cache() {
        let tmp = TempDir::new().unwrap();
        let paths = LauncherPaths::portable(tmp.path().join("launcher"));
        paths.initialize().unwrap();
        seed_tournament_instance(&paths, "mcc-old");
        let loaded = loaded_manifest_for_test("mcc-new", true);

        let report =
            TournamentService::reconcile_retired_instances(&paths, &loaded, &HashSet::new(), 1_000)
                .unwrap();
        assert!(report.pending.is_empty());
        assert!(report.auto_deleted.is_empty());
        assert!(paths.instance_json("mcc-old").is_file());
        assert!(!paths.cache_root.join(RETIREMENT_STATE_REL).exists());
    }

    #[test]
    fn reconcile_grace_cancel_busy_defer_and_auto_delete() {
        let tmp = TempDir::new().unwrap();
        let paths = LauncherPaths::portable(tmp.path().join("launcher"));
        paths.initialize().unwrap();
        seed_tournament_instance(&paths, "mcc-old");
        let new_manifest = loaded_manifest_for_test("mcc-new", false);
        let t0 = 1_700_000_000u64;

        let r1 = TournamentService::reconcile_retired_instances(
            &paths,
            &new_manifest,
            &HashSet::new(),
            t0,
        )
        .unwrap();
        assert_eq!(r1.pending.len(), 1);
        assert_eq!(
            r1.pending[0].remaining_secs,
            TOURNAMENT_RETIREMENT_GRACE_SECS
        );
        assert!(r1.auto_deleted.is_empty());

        // Re-appearing in a live manifest cancels retirement.
        let restored = loaded_manifest_for_test("mcc-old", false);
        let r2 = TournamentService::reconcile_retired_instances(
            &paths,
            &restored,
            &HashSet::new(),
            t0 + 100,
        )
        .unwrap();
        assert!(r2.pending.is_empty());
        assert!(paths.instance_json("mcc-old").is_file());

        // Retiring again restarts grace period; busy instance defers deletion past deadline.
        let t1 = t0 + 500;
        let _ = TournamentService::reconcile_retired_instances(
            &paths,
            &new_manifest,
            &HashSet::new(),
            t1,
        )
        .unwrap();
        let mut busy = HashSet::new();
        busy.insert("mcc-old".to_string());
        let r_busy = TournamentService::reconcile_retired_instances(
            &paths,
            &new_manifest,
            &busy,
            t1 + TOURNAMENT_RETIREMENT_GRACE_SECS,
        )
        .unwrap();
        assert_eq!(r_busy.deferred_busy, vec!["mcc-old".to_string()]);
        assert_eq!(r_busy.pending[0].remaining_secs, 0);
        assert!(paths.instance_json("mcc-old").is_file());

        // Once idle past grace deadline, instance is auto-deleted.
        let r_del = TournamentService::reconcile_retired_instances(
            &paths,
            &new_manifest,
            &HashSet::new(),
            t1 + TOURNAMENT_RETIREMENT_GRACE_SECS + 10,
        )
        .unwrap();
        assert_eq!(r_del.auto_deleted, vec!["mcc-old".to_string()]);
        assert!(!paths.instance_json("mcc-old").is_file());
    }

    #[test]
    fn keep_retired_instance_detaches_tags_and_prevents_deletion() {
        let tmp = TempDir::new().unwrap();
        let paths = LauncherPaths::portable(tmp.path().join("launcher"));
        paths.initialize().unwrap();
        seed_tournament_instance(&paths, "mcc-keep");
        let mc_dir = paths.minecraft_dir("mcc-keep");
        fs::create_dir_all(&mc_dir).unwrap();
        fs::write(mc_dir.join(SYNC_STATE_FILE), "{}").unwrap();
        let new_manifest = loaded_manifest_for_test("mcc-new", false);
        let t0 = 1_700_000_000u64;

        let _ = TournamentService::reconcile_retired_instances(
            &paths,
            &new_manifest,
            &HashSet::new(),
            t0,
        )
        .unwrap();
        TournamentService::keep_retired_instance(&paths, "mcc-keep").unwrap();

        let inst = InstanceStore::new(&paths)
            .load_instance("mcc-keep")
            .unwrap();
        assert!(!inst.tags.iter().any(|t| t == TOURNAMENT_TAG));
        assert!(inst.group.is_empty());
        assert!(!mc_dir.join(SYNC_STATE_FILE).exists());

        let r_after = TournamentService::reconcile_retired_instances(
            &paths,
            &new_manifest,
            &HashSet::new(),
            t0 + TOURNAMENT_RETIREMENT_GRACE_SECS + 1_000,
        )
        .unwrap();
        assert!(r_after.pending.is_empty());
        assert!(r_after.auto_deleted.is_empty());
        assert!(paths.instance_json("mcc-keep").is_file());
    }
}
