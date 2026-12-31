// shortcut: JSON-over-JNI bridge; switch to UniFFI only if high-frequency binary FFI calls are needed

pub mod runtime;

use jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
use jni::{JNIEnv, JavaVM};
use mcw_auth::{AccountStore, MicrosoftAuthClient, OfflineAuth, StoredAccount};
use mcw_minecraft::arguments::ArgumentContext;
use mcw_minecraft::{
    ArgumentBuilder, AssetManager, ClasspathBuilder, LibraryManager, LoaderKind, ModLoaderService,
    VersionManifestService,
};
use mcw_models::account::AccountSource;
use mcw_models::instance::ModLoader;
use mcw_models::progress::{NoopProgressSink, ProgressEvent, ProgressSink, ProgressStage};
use mcw_models::{APP_VERSION, LAUNCHER_NAME};
use mcw_mods::ModManager;
use mcw_net::{DownloadClient, DownloadRequest};
use mcw_providers::{
    load_curseforge_api_key, load_custom_curseforge_api_key, save_custom_curseforge_api_key,
    ApiCache, CurseForgeClient, CurseForgePackRegistry, CurseForgeSearchParams, ModpackExportMode,
    ModpackExportOptions, ModpackInstallReport, ModpackInstaller, ModpackProgressCallback,
    ModrinthClient, ModrinthSearchParams, ProviderError,
};
use mcw_runtime::{
    detect_available_memory_mb, detect_mods_required_java, detect_total_memory_mb, JavaMajorPolicy,
};
use mcw_storage::{atomic_write_json, InstanceStore, LauncherPaths};
use mcw_updater::{UpdateChannel, UpdateChecker};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

static CORE: OnceLock<Mutex<Option<Arc<McwAndroidCore>>>> = OnceLock::new();

fn core_slot() -> &'static Mutex<Option<Arc<McwAndroidCore>>> {
    CORE.get_or_init(|| Mutex::new(None))
}

fn ok_json<T: Serialize>(data: T) -> String {
    match serde_json::to_value(data) {
        Ok(val) => json!({ "ok": true, "data": val }).to_string(),
        Err(e) => err_json(format!("Serialization error: {e}")),
    }
}

fn err_json(msg: impl Into<String>) -> String {
    json!({ "ok": false, "error": msg.into() }).to_string()
}

fn req_str<'a>(v: &'a Value, key: &str) -> Result<&'a str, String> {
    v.get(key)
        .and_then(|x| x.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("Missing or empty string field '{key}'"))
}

fn opt_str(v: &Value, key: &str) -> Option<String> {
    v.get(key)
        .and_then(|x| x.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
}

fn opt_loader(v: &Value) -> Option<String> {
    opt_str(v, "loader")
        .filter(|s| !s.eq_ignore_ascii_case("all") && !s.eq_ignore_ascii_case("vanilla"))
}

fn validate_content_kind(raw: &str) -> Result<&'static str, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "mod" => Ok("mod"),
        "resourcepack" => Ok("resourcepack"),
        "shader" => Ok("shader"),
        other => Err(format!("Unsupported content kind '{other}'")),
    }
}

fn validate_pack_subdir(raw: &str) -> Result<(&'static str, &'static str), String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "resourcepack" => Ok(("resourcepack", "resourcepacks")),
        "shader" => Ok(("shader", "shaderpacks")),
        other => Err(format!("Unsupported pack kind '{other}'")),
    }
}

fn validate_provider_name(raw: &str) -> Result<&'static str, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "modrinth" => Ok("modrinth"),
        "curseforge" => Ok("curseforge"),
        other => Err(format!("Unsupported content provider '{other}'")),
    }
}

fn validate_bare_filename(raw: &str) -> Result<&str, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
    {
        return Err(format!("Invalid file name '{trimmed}'"));
    }
    Ok(trimmed)
}

fn sha256_file_hex(path: &std::path::Path) -> Result<String, String> {
    let mut file = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    std::io::copy(&mut file, &mut hasher).map_err(|e| e.to_string())?;
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

fn finalize_downloaded_update_apk(
    tmp_path: &std::path::Path,
    out_apk: &std::path::Path,
    url: &str,
    expected_sha256: Option<&str>,
) -> Result<PathBuf, String> {
    if let Some(raw_hash) = expected_sha256.map(str::trim).filter(|s| !s.is_empty()) {
        let norm = raw_hash
            .to_ascii_lowercase()
            .strip_prefix("sha256:")
            .unwrap_or(&raw_hash.to_ascii_lowercase())
            .to_string();
        let actual = sha256_file_hex(tmp_path)?;
        if actual != norm {
            let _ = fs::remove_file(tmp_path);
            return Err(format!(
                "Update checksum mismatch (expected {norm}, got {actual})"
            ));
        }
    }

    if let Some(parent) = out_apk.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    let url_path = url
        .split(['?', '#'])
        .next()
        .unwrap_or(url)
        .to_ascii_lowercase();
    let mut extracted_apk = false;
    if url_path.ends_with(".zip") || !url_path.ends_with(".apk") {
        if let Ok(zf) = fs::File::open(tmp_path) {
            if let Ok(mut archive) = zip::ZipArchive::new(zf) {
                let mut target_idx = None;
                for i in 0..archive.len() {
                    let Ok(entry) = archive.by_index(i) else {
                        continue;
                    };
                    if entry.is_dir() {
                        continue;
                    }
                    let Some(enclosed) = entry.enclosed_name() else {
                        continue;
                    };
                    if enclosed
                        .to_string_lossy()
                        .to_ascii_lowercase()
                        .ends_with(".apk")
                    {
                        target_idx = Some(i);
                        break;
                    }
                }
                if let Some(idx) = target_idx {
                    let mut entry = archive.by_index(idx).map_err(|e| e.to_string())?;
                    let mut out = fs::File::create(out_apk).map_err(|e| e.to_string())?;
                    std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
                    extracted_apk = true;
                } else if url_path.ends_with(".zip") {
                    let _ = fs::remove_file(tmp_path);
                    return Err("Downloaded update archive does not contain an .apk file".into());
                }
            } else if url_path.ends_with(".zip") {
                let _ = fs::remove_file(tmp_path);
                return Err("Downloaded update .zip archive is invalid".into());
            }
        }
    }

    if extracted_apk {
        let _ = fs::remove_file(tmp_path);
    } else {
        if out_apk.exists() {
            let _ = fs::remove_file(out_apk);
        }
        if fs::rename(tmp_path, out_apk).is_err() {
            fs::copy(tmp_path, out_apk).map_err(|e| e.to_string())?;
            let _ = fs::remove_file(tmp_path);
        }
    }
    Ok(out_apk.to_path_buf())
}

fn normalize_channel(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "beta" => "beta",
        "alpha" => "alpha",
        _ => "release",
    }
}

fn curseforge_channel_name(release_type: u32) -> &'static str {
    match release_type {
        2 => "beta",
        3 => "alpha",
        _ => "release",
    }
}

fn matches_release_channel(channel: &str, include_beta: bool, include_alpha: bool) -> bool {
    match normalize_channel(channel) {
        "release" => true,
        "beta" => include_beta,
        "alpha" => include_alpha,
        _ => true,
    }
}

fn split_cf_game_versions(tags: &[String]) -> (Vec<String>, Vec<String>) {
    let mut mc_versions = Vec::new();
    let mut loaders = Vec::new();
    for raw in tags {
        let t = raw.trim();
        if t.is_empty() {
            continue;
        }
        let low = t.to_ascii_lowercase();
        if matches!(
            low.as_str(),
            "fabric" | "quilt" | "forge" | "neoforge" | "legacyfabric" | "legacy-fabric"
        ) {
            if !loaders
                .iter()
                .any(|x: &String| x.eq_ignore_ascii_case(&low))
            {
                loaders.push(low);
            }
        } else if t.chars().next().is_some_and(|c| c.is_ascii_digit())
            && !mc_versions.iter().any(|x: &String| x == t)
        {
            mc_versions.push(t.to_string());
        }
    }
    (mc_versions, loaders)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AndroidLaunchPlan {
    pub version_id: String,
    pub main_class: String,
    pub working_dir: String,
    pub natives_dir: String,
    pub required_java_major: u32,
    pub classpath: Vec<String>,
    pub jvm_args: Vec<String>,
    pub game_args: Vec<String>,
    pub android_runtime_ready: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jre_dir: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub libjli_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub renderer_lib: Option<String>,
    #[serde(default)]
    pub lwjgl_ready: bool,
    #[serde(default)]
    pub env_vars: Vec<(String, String)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub disabled_incompatible_mods: Vec<String>,
}

pub const MCW_RUNTIME_ACCESS_TOKEN_PLACEHOLDER: &str = "${MCW_RUNTIME_ACCESS_TOKEN}";

pub struct McwAndroidCore {
    paths: LauncherPaths,
    rt: tokio::runtime::Runtime,
    client: DownloadClient,
    app_native_lib_dir: Mutex<Option<PathBuf>>,
}

impl McwAndroidCore {
    pub fn new(root: PathBuf) -> Result<Self, String> {
        let paths = LauncherPaths::portable(root);
        paths.initialize().map_err(|e| e.to_string())?;
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .map_err(|e| format!("Failed to start async runtime: {e}"))?;
        let client = DownloadClient::new().map_err(|e| e.to_string())?;
        Ok(Self {
            paths,
            rt,
            client,
            app_native_lib_dir: Mutex::new(None),
        })
    }

    pub fn set_native_lib_dir(&self, dir: PathBuf) {
        if let Ok(mut guard) = self.app_native_lib_dir.lock() {
            *guard = Some(dir);
        }
    }

    fn native_lib_dir(&self) -> Option<PathBuf> {
        self.app_native_lib_dir.lock().ok().and_then(|g| g.clone())
    }

    pub fn dispatch(&self, action: &str, payload_json: &str) -> String {
        match self.dispatch_inner(action, payload_json) {
            Ok(val) => ok_json(val),
            Err(err) => err_json(err),
        }
    }

    fn plan_path(&self, instance_id: &str) -> PathBuf {
        self.paths
            .instance_dir(instance_id)
            .join(".mcw")
            .join("android-launch-plan.json")
    }

    fn dispatch_inner(&self, action: &str, payload_json: &str) -> Result<Value, String> {
        let payload: Value = if payload_json.trim().is_empty() {
            json!({})
        } else {
            serde_json::from_str(payload_json).map_err(|e| format!("Invalid JSON payload: {e}"))?
        };

        match action {
            "system_info" => Ok(json!({
                "root": self.paths.project_root.to_string_lossy(),
                "total_memory_mb": detect_total_memory_mb(),
                "available_memory_mb": detect_available_memory_mb(),
                "arch": std::env::consts::ARCH,
                "app_version": APP_VERSION,
            })),
            "list_instances" => {
                let list = InstanceStore::new(&self.paths)
                    .list_instances()
                    .map_err(|e| e.to_string())?;
                serde_json::to_value(list).map_err(|e| e.to_string())
            }
            "create_instance" => {
                let name = req_str(&payload, "name")?;
                let version_id = req_str(&payload, "version_id")?;
                let loader_name = payload
                    .get("loader")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("vanilla")
                    .to_ascii_lowercase();
                let loader_version = payload
                    .get("loader_version")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or(if loader_name == "vanilla" {
                        "-1"
                    } else {
                        "latest"
                    });
                let loader = ModLoader {
                    name: loader_name,
                    version: loader_version.to_string(),
                };
                let (inst, _) = InstanceStore::new(&self.paths)
                    .create_instance(name, version_id, loader)
                    .map_err(|e| e.to_string())?;
                serde_json::to_value(inst).map_err(|e| e.to_string())
            }
            "delete_instance" => {
                let id = req_str(&payload, "instance_id")?;
                InstanceStore::new(&self.paths)
                    .delete_instance(id)
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "deleted": id }))
            }
            "get_instance_settings" => {
                let id = req_str(&payload, "instance_id")?;
                let (inst, settings) = InstanceStore::new(&self.paths)
                    .get_instance(id)
                    .map_err(|e| e.to_string())?;
                let total_mb = detect_total_memory_mb();
                let safe_max_mb = (total_mb.saturating_mul(3) / 4).max(512);
                Ok(json!({
                    "instance_id": inst.instance_id,
                    "name": inst.name,
                    "min_memory": settings.min_memory,
                    "max_memory": settings.max_memory,
                    "jvm_arguments": settings.jvm_arguments,
                    "total_memory_mb": total_mb,
                    "safe_max_memory_mb": safe_max_mb,
                }))
            }
            "save_instance_settings" => {
                let id = req_str(&payload, "instance_id")?;
                let store = InstanceStore::new(&self.paths);
                let (_inst, mut settings) = store.get_instance(id).map_err(|e| e.to_string())?;
                let req_min = payload
                    .get("min_memory")
                    .and_then(|v| v.as_u64())
                    .map(|n| n as u32)
                    .unwrap_or(settings.min_memory);
                let req_max = payload
                    .get("max_memory")
                    .and_then(|v| v.as_u64())
                    .map(|n| n as u32)
                    .unwrap_or(settings.max_memory);
                let (min_mb, max_mb) =
                    runtime::clamp_android_memory_mb(req_min, req_max, detect_total_memory_mb());
                settings.min_memory = min_mb;
                settings.max_memory = max_mb;
                if let Some(arr) = payload.get("jvm_arguments").and_then(|v| v.as_array()) {
                    settings.jvm_arguments = arr
                        .iter()
                        .filter_map(|v| v.as_str())
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(String::from)
                        .collect();
                } else if let Some(raw) = payload.get("jvm_args_text").and_then(|v| v.as_str()) {
                    settings.jvm_arguments = raw
                        .split_whitespace()
                        .filter(|s| !s.is_empty())
                        .map(String::from)
                        .collect();
                }
                store
                    .save_settings(id, &settings)
                    .map_err(|e| e.to_string())?;
                Ok(json!({
                    "instance_id": id,
                    "min_memory": settings.min_memory,
                    "max_memory": settings.max_memory,
                    "jvm_arguments": settings.jvm_arguments,
                }))
            }
            "rename_instance" => {
                let id = req_str(&payload, "instance_id")?;
                let new_name = req_str(&payload, "new_name")?;
                let updated = InstanceStore::new(&self.paths)
                    .rename_instance(id, new_name)
                    .map_err(|e| e.to_string())?;
                serde_json::to_value(updated).map_err(|e| e.to_string())
            }
            "clone_instance" => {
                let id = req_str(&payload, "instance_id")?;
                let new_name = req_str(&payload, "new_name")?;
                let include_saves = payload
                    .get("include_saves")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(true);
                let cloned = InstanceStore::new(&self.paths)
                    .clone_instance(id, new_name, include_saves)
                    .map_err(|e| e.to_string())?;
                serde_json::to_value(cloned).map_err(|e| e.to_string())
            }
            "get_launch_plan" => {
                let id = req_str(&payload, "instance_id")?;
                let path = self.plan_path(id);
                if !path.is_file() {
                    return Ok(Value::Null);
                }
                let raw = fs::read_to_string(&path).map_err(|e| e.to_string())?;
                serde_json::from_str(&raw).map_err(|e| e.to_string())
            }
            "list_accounts" => {
                let list = AccountStore::new(&self.paths)
                    .list()
                    .map_err(|e| e.to_string())?;
                serde_json::to_value(list).map_err(|e| e.to_string())
            }
            "add_offline_account" => {
                let username = req_str(&payload, "username")?;
                let auth = OfflineAuth::authenticate(username).map_err(|e| e.to_string())?;
                let acc = StoredAccount {
                    uuid: auth.uuid,
                    username: auth.player_name,
                    account_type: AccountSource::Offline,
                    skin_url: None,
                    active: true,
                };
                let saved = AccountStore::new(&self.paths)
                    .upsert(acc, true)
                    .map_err(|e| e.to_string())?;
                serde_json::to_value(saved).map_err(|e| e.to_string())
            }
            "set_active_account" => {
                let id = req_str(&payload, "uuid")?;
                let store = AccountStore::new(&self.paths);
                let acc = store.find(id).map_err(|e| e.to_string())?;
                let saved = store.upsert(acc, true).map_err(|e| e.to_string())?;
                serde_json::to_value(saved).map_err(|e| e.to_string())
            }
            "remove_account" => {
                let id = req_str(&payload, "uuid")?;
                let removed = AccountStore::new(&self.paths)
                    .remove(id)
                    .map_err(|e| e.to_string())?;
                serde_json::to_value(removed).map_err(|e| e.to_string())
            }
            "ms_device_code_start" => {
                let dc = self.rt.block_on(async {
                    MicrosoftAuthClient::new()
                        .map_err(|e| e.to_string())?
                        .request_device_code()
                        .await
                        .map_err(|e| e.to_string())
                })?;
                serde_json::to_value(dc).map_err(|e| e.to_string())
            }
            "ms_device_code_poll" => {
                let device_code = req_str(&payload, "device_code")?.to_string();
                let interval = payload
                    .get("interval")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(5);
                let expires_in = payload
                    .get("expires_in")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(900);
                let login = self.rt.block_on(async {
                    let ms = MicrosoftAuthClient::new().map_err(|e| e.to_string())?;
                    let oauth = ms
                        .poll_device_code(&device_code, interval, expires_in)
                        .await
                        .map_err(|e| e.to_string())?;
                    ms.complete_minecraft_chain(oauth)
                        .await
                        .map_err(|e| e.to_string())
                })?;
                let store = AccountStore::new(&self.paths);
                if let Some(ref rt) = login.refresh_token {
                    store
                        .store_refresh_token(&login.authentication.uuid, rt)
                        .map_err(|e| e.to_string())?;
                }
                let acc = StoredAccount {
                    uuid: login.authentication.uuid,
                    username: login.profile.name.clone(),
                    account_type: AccountSource::Microsoft,
                    skin_url: login.profile.active_skin_url(),
                    active: true,
                };
                let saved = store.upsert(acc, true).map_err(|e| e.to_string())?;
                serde_json::to_value(saved).map_err(|e| e.to_string())
            }
            "list_versions" => {
                let include_snapshots = payload
                    .get("include_snapshots")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let refresh = payload
                    .get("refresh")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let limit = payload.get("limit").and_then(|v| v.as_u64()).unwrap_or(40) as usize;
                let manifest = self.rt.block_on(async {
                    VersionManifestService::new(&self.paths, &self.client)
                        .get_manifest(refresh)
                        .await
                        .map_err(|e| e.to_string())
                })?;
                let mut versions: Vec<_> = manifest
                    .versions
                    .into_iter()
                    .filter(|v| include_snapshots || v.version_type == "release")
                    .collect();
                versions.truncate(limit);
                serde_json::to_value(versions).map_err(|e| e.to_string())
            }
            "list_mods" => {
                let id = req_str(&payload, "instance_id")?;
                let mods_dir = self.paths.minecraft_dir(id).join("mods");
                let mods = ModManager::new(&mods_dir).list();
                serde_json::to_value(mods).map_err(|e| e.to_string())
            }
            "toggle_mod" => {
                let id = req_str(&payload, "instance_id")?;
                let file_name = req_str(&payload, "file_name")?;
                let enable = payload
                    .get("enable")
                    .and_then(|v| v.as_bool())
                    .ok_or_else(|| "Missing boolean field 'enable'".to_string())?;
                let mods_dir = self.paths.minecraft_dir(id).join("mods");
                let updated = ModManager::new(&mods_dir)
                    .set_enabled(file_name, enable)
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "path": updated.to_string_lossy() }))
            }
            "delete_mod" => {
                let id = req_str(&payload, "instance_id")?;
                let file_name = req_str(&payload, "file_name")?;
                let mods_dir = self.paths.minecraft_dir(id).join("mods");
                ModManager::new(&mods_dir)
                    .delete(file_name)
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "deleted": file_name }))
            }
            "import_local_mod" => {
                let id = req_str(&payload, "instance_id")?;
                let src = PathBuf::from(req_str(&payload, "path")?);
                if !src.is_file() {
                    return Err(format!("Mod file not found: {}", src.display()));
                }
                let raw_name = opt_str(&payload, "file_name").unwrap_or_else(|| {
                    src.file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or_default()
                        .to_string()
                });
                let file_name = raw_name.trim();
                if file_name.is_empty()
                    || file_name.contains('/')
                    || file_name.contains('\\')
                    || file_name.contains("..")
                {
                    return Err(format!("Invalid mod file name '{file_name}'"));
                }
                if !file_name.to_ascii_lowercase().ends_with(".jar") {
                    return Err(format!(
                        "Only .jar mod files can be imported (got '{file_name}')"
                    ));
                }
                let mods_dir = self.paths.minecraft_dir(id).join("mods");
                fs::create_dir_all(&mods_dir).map_err(|e| e.to_string())?;
                let dest = mods_dir.join(file_name);
                fs::copy(&src, &dest).map_err(|e| e.to_string())?;
                let disabled = runtime::disable_android_incompatible_mods(&mods_dir);
                Ok(json!({
                    "file_name": file_name,
                    "path": dest.to_string_lossy(),
                    "disabled_incompatible_mods": disabled,
                }))
            }
            "import_local_modpack" => {
                let archive_path = PathBuf::from(req_str(&payload, "path")?);
                if !archive_path.is_file() {
                    return Err(format!(
                        "Modpack archive not found: {}",
                        archive_path.display()
                    ));
                }
                let name_override = opt_str(&payload, "name");
                let cf_cache =
                    ApiCache::shared(&self.paths.cache_root.join("curseforge.sqlite")).ok();
                let cf = CurseForgeClient::from_root(&self.paths.project_root, cf_cache).ok();
                let report = self.rt.block_on(async {
                    ModpackInstaller::install_from_archive_with_progress(
                        &self.paths,
                        &archive_path,
                        name_override.as_deref(),
                        &self.client,
                        cf.as_ref(),
                        None,
                    )
                    .await
                    .map_err(|e| e.to_string())
                })?;
                let _ = runtime::disable_android_incompatible_mods(
                    &self.paths.minecraft_dir(&report.instance_id).join("mods"),
                );
                serde_json::to_value(report).map_err(|e| e.to_string())
            }
            "export_instance_mcwpack" => {
                let id = req_str(&payload, "instance_id")?;
                let output_path = PathBuf::from(req_str(&payload, "output_path")?);
                let include_saves = payload
                    .get("include_saves")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(true);
                let options = ModpackExportOptions {
                    mode: ModpackExportMode::Portable { full: true },
                    include_saves,
                    disable_mod_repair_and_updates: false,
                    disable_launch_checking: false,
                    ..Default::default()
                };
                let count =
                    ModpackInstaller::export_instance(&self.paths, id, &output_path, &options)
                        .map_err(|e| e.to_string())?;
                Ok(json!({
                    "instance_id": id,
                    "output_path": output_path.to_string_lossy(),
                    "exported_files": count,
                }))
            }
            "curseforge_key_status" => Ok(json!({
                "configured": load_curseforge_api_key(Some(&self.paths.project_root)).is_some(),
                "has_custom": load_custom_curseforge_api_key(&self.paths.config_root).is_some(),
            })),
            "set_curseforge_api_key" => {
                let api_key = payload
                    .get("api_key")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                save_custom_curseforge_api_key(&self.paths.config_root, api_key)
                    .map_err(|e| e.to_string())?;
                Ok(json!({
                    "configured": load_curseforge_api_key(Some(&self.paths.project_root)).is_some(),
                    "has_custom": load_custom_curseforge_api_key(&self.paths.config_root).is_some(),
                }))
            }
            "search_modpacks" => {
                let provider = req_str(&payload, "provider")?.to_ascii_lowercase();
                let query = payload
                    .get("query")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let game_version = opt_str(&payload, "game_version");
                let loader = opt_loader(&payload);
                let limit = payload
                    .get("limit")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(20)
                    .min(50) as u32;
                match provider.as_str() {
                    "modrinth" => {
                        let cache =
                            ApiCache::shared(&self.paths.cache_root.join("modrinth.sqlite")).ok();
                        let res = self.rt.block_on(async {
                            ModrinthClient::new(cache)
                                .map_err(|e| e.to_string())?
                                .search(&ModrinthSearchParams {
                                    query,
                                    project_type: "modpack".to_string(),
                                    loader,
                                    game_version,
                                    limit,
                                    ..Default::default()
                                })
                                .await
                                .map_err(|e| e.to_string())
                        })?;
                        let items: Vec<Value> = res
                            .hits
                            .into_iter()
                            .map(|hit| {
                                let website_url =
                                    format!("https://modrinth.com/modpack/{}", hit.slug);
                                json!({
                                    "provider": "modrinth",
                                    "id": hit.project_id,
                                    "slug": hit.slug,
                                    "title": hit.title,
                                    "description": hit.description,
                                    "author": hit.author,
                                    "downloads": hit.downloads,
                                    "website_url": website_url,
                                })
                            })
                            .collect();
                        Ok(Value::Array(items))
                    }
                    "curseforge" => {
                        let cache =
                            ApiCache::shared(&self.paths.cache_root.join("curseforge.sqlite")).ok();
                        let res = self.rt.block_on(async {
                            CurseForgeClient::from_root(&self.paths.project_root, cache)
                                .map_err(|e| e.to_string())?
                                .search(&CurseForgeSearchParams {
                                    query,
                                    kind: "modpack".to_string(),
                                    loader,
                                    game_version,
                                    page_size: limit,
                                    ..Default::default()
                                })
                                .await
                                .map_err(|e| e.to_string())
                        })?;
                        let items: Vec<Value> = res
                            .data
                            .into_iter()
                            .map(|m| {
                                let author = m.primary_author();
                                let website_url = m
                                    .links
                                    .as_ref()
                                    .and_then(|l| l.website_url.clone())
                                    .unwrap_or_else(|| {
                                        format!(
                                            "https://www.curseforge.com/minecraft/modpacks/{}",
                                            m.slug
                                        )
                                    });
                                json!({
                                    "provider": "curseforge",
                                    "id": m.id.to_string(),
                                    "slug": m.slug,
                                    "title": m.name,
                                    "description": m.summary,
                                    "author": author,
                                    "downloads": m.download_count,
                                    "website_url": website_url,
                                })
                            })
                            .collect();
                        Ok(Value::Array(items))
                    }
                    other => Err(format!("Unsupported modpack provider '{other}'")),
                }
            }
            "list_modpack_versions" => {
                let provider = req_str(&payload, "provider")?.to_ascii_lowercase();
                let project_id = req_str(&payload, "project_id")?;
                let game_version = opt_str(&payload, "game_version");
                let loader = opt_loader(&payload);
                let include_beta = payload
                    .get("include_beta")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let include_alpha = payload
                    .get("include_alpha")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let limit = payload
                    .get("limit")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(40)
                    .min(50) as usize;
                match provider.as_str() {
                    "modrinth" => {
                        let cache =
                            ApiCache::shared(&self.paths.cache_root.join("modrinth.sqlite")).ok();
                        let versions = self.rt.block_on(async {
                            let mr = ModrinthClient::new(cache).map_err(|e| e.to_string())?;
                            let mut list = mr
                                .list_versions(
                                    project_id,
                                    loader.as_deref(),
                                    game_version.as_deref(),
                                )
                                .await
                                .map_err(|e| e.to_string())?;
                            if list.is_empty() && game_version.is_some() {
                                list = mr
                                    .list_versions(project_id, loader.as_deref(), None)
                                    .await
                                    .map_err(|e| e.to_string())?;
                            }
                            if list.is_empty() && loader.is_some() {
                                list = mr
                                    .list_versions(project_id, None, None)
                                    .await
                                    .map_err(|e| e.to_string())?;
                            }
                            Ok::<_, String>(list)
                        })?;
                        let items: Vec<Value> = versions
                            .into_iter()
                            .filter(|v| {
                                v.primary_file().is_some()
                                    && matches_release_channel(
                                        &v.version_type,
                                        include_beta,
                                        include_alpha,
                                    )
                            })
                            .take(limit)
                            .map(|v| {
                                let primary = v.primary_file().unwrap();
                                let display = if v.name.trim().is_empty() {
                                    v.version_number.clone()
                                } else {
                                    v.name.clone()
                                };
                                json!({
                                    "id": v.id,
                                    "name": display,
                                    "version_number": v.version_number,
                                    "channel": normalize_channel(&v.version_type),
                                    "game_versions": v.game_versions,
                                    "loaders": v.loaders,
                                    "file_name": primary.filename,
                                    "file_size": primary.size,
                                })
                            })
                            .collect();
                        Ok(Value::Array(items))
                    }
                    "curseforge" => {
                        let mod_id: u64 = project_id
                            .parse()
                            .map_err(|_| format!("Invalid CurseForge mod_id '{project_id}'"))?;
                        let cache =
                            ApiCache::shared(&self.paths.cache_root.join("curseforge.sqlite")).ok();
                        let files = self.rt.block_on(async {
                            let cf = CurseForgeClient::from_root(&self.paths.project_root, cache)
                                .map_err(|e| e.to_string())?;
                            let mut list = cf
                                .get_mod_files(mod_id, game_version.as_deref(), loader.as_deref())
                                .await
                                .map_err(|e| e.to_string())?;
                            if list.is_empty() && game_version.is_some() {
                                list = cf
                                    .get_mod_files(mod_id, None, loader.as_deref())
                                    .await
                                    .map_err(|e| e.to_string())?;
                            }
                            if list.is_empty() && loader.is_some() {
                                list = cf
                                    .get_mod_files(mod_id, None, None)
                                    .await
                                    .map_err(|e| e.to_string())?;
                            }
                            Ok::<_, String>(list)
                        })?;
                        let items: Vec<Value> = files
                            .into_iter()
                            .filter(|f| {
                                matches_release_channel(
                                    curseforge_channel_name(f.release_type),
                                    include_beta,
                                    include_alpha,
                                )
                            })
                            .take(limit)
                            .map(|f| {
                                let (mc_versions, loaders) =
                                    split_cf_game_versions(&f.game_versions);
                                let display = if f.display_name.trim().is_empty() {
                                    f.file_name.clone()
                                } else {
                                    f.display_name.clone()
                                };
                                json!({
                                    "id": f.id.to_string(),
                                    "name": display,
                                    "version_number": f.file_name,
                                    "channel": curseforge_channel_name(f.release_type),
                                    "game_versions": mc_versions,
                                    "loaders": loaders,
                                    "file_name": f.file_name,
                                    "file_size": f.file_length,
                                })
                            })
                            .collect();
                        Ok(Value::Array(items))
                    }
                    other => Err(format!("Unsupported modpack provider '{other}'")),
                }
            }
            "install_modpack" => {
                let report =
                    self.install_modpack_from_payload(&payload, Arc::new(NoopProgressSink))?;
                serde_json::to_value(report).map_err(|e| e.to_string())
            }
            "search_modrinth" => {
                let query = payload
                    .get("query")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let game_version = payload
                    .get("game_version")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.trim().is_empty())
                    .map(String::from);
                let loader = payload
                    .get("loader")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.trim().is_empty() && !s.eq_ignore_ascii_case("vanilla"))
                    .map(String::from);
                let limit = payload
                    .get("limit")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(20)
                    .min(50) as u32;
                let cache = ApiCache::shared(&self.paths.cache_root.join("modrinth.sqlite")).ok();
                let res = self.rt.block_on(async {
                    ModrinthClient::new(cache)
                        .map_err(|e| e.to_string())?
                        .search(&ModrinthSearchParams {
                            query,
                            project_type: "mod".to_string(),
                            loader,
                            game_version,
                            limit,
                            ..Default::default()
                        })
                        .await
                        .map_err(|e| e.to_string())
                })?;
                serde_json::to_value(res).map_err(|e| e.to_string())
            }
            "install_modrinth" => {
                let id = req_str(&payload, "instance_id")?;
                let project_id = req_str(&payload, "project_id")?;
                let (inst, _) = InstanceStore::new(&self.paths)
                    .get_instance(id)
                    .map_err(|e| e.to_string())?;
                let mods_dir = self.paths.minecraft_dir(id).join("mods");
                fs::create_dir_all(&mods_dir).map_err(|e| e.to_string())?;
                let cache = ApiCache::shared(&self.paths.cache_root.join("modrinth.sqlite")).ok();
                let installed = self.rt.block_on(async {
                    ModrinthClient::new(cache)
                        .map_err(|e| e.to_string())?
                        .install_with_dependencies(
                            project_id,
                            &inst.version_id,
                            &inst.mod_loader.name,
                            &mods_dir,
                            &self.client,
                        )
                        .await
                        .map_err(|e| e.to_string())
                })?;
                let names: Vec<String> = installed
                    .into_iter()
                    .map(|f| {
                        f.file_path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or_default()
                            .to_string()
                    })
                    .collect();
                Ok(json!({ "installed": names }))
            }
            "search_content" => {
                let provider = validate_provider_name(req_str(&payload, "provider")?)?;
                let kind = validate_content_kind(req_str(&payload, "kind")?)?;
                let query = payload
                    .get("query")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let game_version = opt_str(&payload, "game_version");
                let loader = if kind == "mod" {
                    opt_loader(&payload)
                } else {
                    None
                };
                let limit = payload
                    .get("limit")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(20)
                    .min(50) as u32;
                match provider {
                    "modrinth" => {
                        let cache =
                            ApiCache::shared(&self.paths.cache_root.join("modrinth.sqlite")).ok();
                        let res = self.rt.block_on(async {
                            ModrinthClient::new(cache)
                                .map_err(|e| e.to_string())?
                                .search(&ModrinthSearchParams {
                                    query,
                                    project_type: kind.to_string(),
                                    loader,
                                    game_version,
                                    limit,
                                    ..Default::default()
                                })
                                .await
                                .map_err(|e| e.to_string())
                        })?;
                        let items: Vec<Value> = res
                            .hits
                            .into_iter()
                            .map(|hit| {
                                let mr_path = match kind {
                                    "resourcepack" => "resourcepack",
                                    "shader" => "shader",
                                    _ => "mod",
                                };
                                json!({
                                    "provider": "modrinth",
                                    "kind": kind,
                                    "id": hit.project_id,
                                    "slug": hit.slug,
                                    "title": hit.title,
                                    "description": hit.description,
                                    "author": hit.author,
                                    "downloads": hit.downloads,
                                    "website_url": format!("https://modrinth.com/{mr_path}/{}", hit.slug),
                                })
                            })
                            .collect();
                        Ok(Value::Array(items))
                    }
                    _ => {
                        let cache =
                            ApiCache::shared(&self.paths.cache_root.join("curseforge.sqlite")).ok();
                        let res = self.rt.block_on(async {
                            CurseForgeClient::from_root(&self.paths.project_root, cache)
                                .map_err(|e| e.to_string())?
                                .search(&CurseForgeSearchParams {
                                    query,
                                    kind: kind.to_string(),
                                    loader,
                                    game_version,
                                    page_size: limit,
                                    ..Default::default()
                                })
                                .await
                                .map_err(|e| e.to_string())
                        })?;
                        let cf_seg = match kind {
                            "resourcepack" => "texture-packs",
                            "shader" => "shaders",
                            _ => "mc-mods",
                        };
                        let items: Vec<Value> = res
                            .data
                            .into_iter()
                            .map(|m| {
                                let author = m.primary_author();
                                let website_url = m
                                    .links
                                    .as_ref()
                                    .and_then(|l| l.website_url.clone())
                                    .unwrap_or_else(|| {
                                        format!(
                                            "https://www.curseforge.com/minecraft/{cf_seg}/{}",
                                            m.slug
                                        )
                                    });
                                json!({
                                    "provider": "curseforge",
                                    "kind": kind,
                                    "id": m.id.to_string(),
                                    "slug": m.slug,
                                    "title": m.name,
                                    "description": m.summary,
                                    "author": author,
                                    "downloads": m.download_count,
                                    "website_url": website_url,
                                })
                            })
                            .collect();
                        Ok(Value::Array(items))
                    }
                }
            }
            "install_content" => {
                let id = req_str(&payload, "instance_id")?;
                let provider = validate_provider_name(req_str(&payload, "provider")?)?;
                let kind = validate_content_kind(req_str(&payload, "kind")?)?;
                let project_id = req_str(&payload, "project_id")?;
                let slug = opt_str(&payload, "slug");
                let (inst, _) = InstanceStore::new(&self.paths)
                    .get_instance(id)
                    .map_err(|e| e.to_string())?;
                let mc_dir = self.paths.minecraft_dir(id);
                let target_dir = match kind {
                    "resourcepack" => mc_dir.join("resourcepacks"),
                    "shader" => mc_dir.join("shaderpacks"),
                    _ => mc_dir.join("mods"),
                };
                fs::create_dir_all(&target_dir).map_err(|e| e.to_string())?;

                match provider {
                    "modrinth" => {
                        let cache =
                            ApiCache::shared(&self.paths.cache_root.join("modrinth.sqlite")).ok();
                        let names = self.rt.block_on(async {
                            let mr = ModrinthClient::new(cache).map_err(|e| e.to_string())?;
                            if kind == "mod" {
                                let files = mr
                                    .install_with_dependencies(
                                        project_id,
                                        &inst.version_id,
                                        &inst.mod_loader.name,
                                        &target_dir,
                                        &self.client,
                                    )
                                    .await
                                    .map_err(|e| e.to_string())?;
                                Ok::<Vec<String>, String>(
                                    files
                                        .into_iter()
                                        .map(|f| {
                                            f.file_path
                                                .file_name()
                                                .and_then(|n| n.to_str())
                                                .unwrap_or_default()
                                                .to_string()
                                        })
                                        .collect(),
                                )
                            } else {
                                let dest = mr
                                    .install_content_pack(
                                        project_id,
                                        &inst.version_id,
                                        &target_dir,
                                        &self.client,
                                    )
                                    .await
                                    .map_err(|e| e.to_string())?;
                                Ok(vec![dest
                                    .file_name()
                                    .and_then(|n| n.to_str())
                                    .unwrap_or_default()
                                    .to_string()])
                            }
                        })?;
                        let disabled = if kind == "mod" {
                            runtime::disable_android_incompatible_mods(&target_dir)
                        } else {
                            Vec::new()
                        };
                        Ok(json!({
                            "manual_download": false,
                            "installed": names,
                            "disabled_incompatible_mods": disabled,
                        }))
                    }
                    _ => {
                        let mod_id: u64 = project_id
                            .parse()
                            .map_err(|_| format!("Invalid CurseForge mod_id '{project_id}'"))?;
                        let cache =
                            ApiCache::shared(&self.paths.cache_root.join("curseforge.sqlite")).ok();
                        let res = self.rt.block_on(async {
                            let cf = CurseForgeClient::from_root(&self.paths.project_root, cache)?;
                            if kind == "mod" {
                                cf.install_mod(
                                    mod_id,
                                    slug.as_deref(),
                                    &inst.version_id,
                                    &inst.mod_loader.name,
                                    &target_dir,
                                    &self.client,
                                )
                                .await
                            } else {
                                cf.install_content_pack(
                                    mod_id,
                                    slug.as_deref(),
                                    &inst.version_id,
                                    &target_dir,
                                    &self.client,
                                )
                                .await
                            }
                        });
                        match res {
                            Ok(dest) => {
                                let disabled = if kind == "mod" {
                                    runtime::disable_android_incompatible_mods(&target_dir)
                                } else {
                                    Vec::new()
                                };
                                Ok(json!({
                                    "manual_download": false,
                                    "installed": [dest.file_name().and_then(|n| n.to_str()).unwrap_or_default()],
                                    "disabled_incompatible_mods": disabled,
                                }))
                            }
                            Err(ProviderError::ManualDownloadRequired {
                                mod_id,
                                file_id,
                                file_name,
                                website_url,
                            }) => Ok(json!({
                                "manual_download": true,
                                "mod_id": mod_id,
                                "file_id": file_id,
                                "file_name": file_name,
                                "website_url": website_url,
                            })),
                            Err(e) => Err(e.to_string()),
                        }
                    }
                }
            }
            "list_content_packs" => {
                let id = req_str(&payload, "instance_id")?;
                let (_kind, subdir) = validate_pack_subdir(req_str(&payload, "kind")?)?;
                let dir = self.paths.minecraft_dir(id).join(subdir);
                if !dir.is_dir() {
                    return Ok(Value::Array(Vec::new()));
                }
                let mut entries: Vec<(String, Value)> = fs::read_dir(&dir)
                    .map_err(|e| e.to_string())?
                    .filter_map(|e| e.ok())
                    .filter_map(|entry| {
                        let name = entry.file_name().to_string_lossy().to_string();
                        if name.starts_with('.') {
                            return None;
                        }
                        let meta = entry.metadata().ok()?;
                        Some((
                            name.to_ascii_lowercase(),
                            json!({
                                "file_name": name,
                                "size_bytes": if meta.is_file() { meta.len() } else { 0 },
                                "is_dir": meta.is_dir(),
                            }),
                        ))
                    })
                    .collect();
                entries.sort_by(|a, b| a.0.cmp(&b.0));
                Ok(Value::Array(entries.into_iter().map(|(_, v)| v).collect()))
            }
            "delete_content_pack" => {
                let id = req_str(&payload, "instance_id")?;
                let (_kind, subdir) = validate_pack_subdir(req_str(&payload, "kind")?)?;
                let file_name = validate_bare_filename(req_str(&payload, "file_name")?)?;
                let target = self.paths.minecraft_dir(id).join(subdir).join(file_name);
                if target.is_file() {
                    fs::remove_file(&target).map_err(|e| e.to_string())?;
                } else if target.is_dir() {
                    fs::remove_dir_all(&target).map_err(|e| e.to_string())?;
                } else {
                    return Err(format!("Pack '{file_name}' not found"));
                }
                Ok(json!({ "deleted": file_name }))
            }
            "set_native_lib_dir" => {
                let path = req_str(&payload, "path")?;
                self.set_native_lib_dir(PathBuf::from(path));
                Ok(json!({ "native_lib_dir": path }))
            }
            "resolve_play_auth" => {
                let store = AccountStore::new(&self.paths);
                let auth = match store.active_account().map_err(|e| e.to_string())? {
                    None => OfflineAuth::authenticate("Player").map_err(|e| e.to_string())?,
                    Some(acc) if acc.account_type == AccountSource::Offline => {
                        OfflineAuth::authenticate(&acc.username).map_err(|e| e.to_string())?
                    }
                    Some(acc) => {
                        let rt_token = store
                            .load_refresh_token(&acc.uuid)
                            .map_err(|e| format!("Microsoft session missing: {e}"))?;
                        let login = self.rt.block_on(async {
                            let ms = MicrosoftAuthClient::new().map_err(|e| e.to_string())?;
                            let oauth = ms
                                .refresh_microsoft_token(&rt_token)
                                .await
                                .map_err(|e| e.to_string())?;
                            ms.complete_minecraft_chain(oauth)
                                .await
                                .map_err(|e| e.to_string())
                        })?;
                        if let Some(ref rotated) = login.refresh_token {
                            let _ = store.store_refresh_token(&login.authentication.uuid, rotated);
                        }
                        login.authentication
                    }
                };
                serde_json::to_value(auth).map_err(|e| e.to_string())
            }
            "prepare_instance" => {
                let id = req_str(&payload, "instance_id")?;
                let prefer_latest_jre = payload
                    .get("prefer_latest_jre")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let plan = self.prepare_instance_with_options(
                    id,
                    prefer_latest_jre,
                    Arc::new(NoopProgressSink),
                )?;
                serde_json::to_value(plan).map_err(|e| e.to_string())
            }
            "runtime_status" => {
                let native_dir = self.native_lib_dir();
                let status = runtime::scan_runtimes_with_native_dir(
                    &self.paths.runtimes_root,
                    native_dir.as_deref(),
                );
                serde_json::to_value(status).map_err(|e| e.to_string())
            }
            "install_android_jre" => {
                let major = payload
                    .get("major")
                    .and_then(|v| v.as_u64())
                    .ok_or_else(|| "Missing numeric field 'major'".to_string())?
                    as u32;
                let installed = self.rt.block_on(runtime::install_jre(
                    &self.paths.runtimes_root,
                    &self.client,
                    major,
                ))?;
                serde_json::to_value(installed).map_err(|e| e.to_string())
            }
            "install_mobileglues" => {
                let installed = self.rt.block_on(runtime::install_mobileglues(
                    &self.paths.runtimes_root,
                    &self.client,
                ))?;
                let _ =
                    runtime::ensure_mobileglues_config(std::path::Path::new(&installed.lib_dir));
                serde_json::to_value(installed).map_err(|e| e.to_string())
            }
            "get_mobileglues_config" => {
                let native_dir = self.native_lib_dir();
                let status = runtime::scan_runtimes_with_native_dir(
                    &self.paths.runtimes_root,
                    native_dir.as_deref(),
                );
                let mg = status
                    .renderers
                    .iter()
                    .find(|r| r.name.to_ascii_lowercase().contains("mobileglues"));
                if let Some(r) = mg {
                    let dir = std::path::Path::new(&r.lib_dir);
                    let _ = runtime::ensure_mobileglues_config(dir);
                    Ok(json!({
                        "installed": true,
                        "config": runtime::load_mobileglues_config(dir),
                    }))
                } else {
                    Ok(json!({
                        "installed": false,
                        "config": runtime::MobileGluesConfig::default(),
                    }))
                }
            }
            "save_mobileglues_config" => {
                let cfg: runtime::MobileGluesConfig =
                    serde_json::from_value(payload).map_err(|e| e.to_string())?;
                let native_dir = self.native_lib_dir();
                let status = runtime::scan_runtimes_with_native_dir(
                    &self.paths.runtimes_root,
                    native_dir.as_deref(),
                );
                let mg = status
                    .renderers
                    .iter()
                    .find(|r| r.name.to_ascii_lowercase().contains("mobileglues"))
                    .ok_or_else(|| "MobileGlues is not installed".to_string())?;
                runtime::save_mobileglues_config(std::path::Path::new(&mg.lib_dir), &cfg)?;
                serde_json::to_value(cfg).map_err(|e| e.to_string())
            }
            "preflight_play" => {
                let id = req_str(&payload, "instance_id")?;
                let plan_path = self.plan_path(id);
                if !plan_path.is_file() {
                    return Ok(Value::Null);
                }
                let raw = fs::read_to_string(&plan_path).map_err(|e| e.to_string())?;
                let mut plan: AndroidLaunchPlan =
                    serde_json::from_str(&raw).map_err(|e| e.to_string())?;

                let mods_dir = self.paths.minecraft_dir(id).join("mods");
                let newly_disabled = runtime::disable_android_incompatible_mods(&mods_dir);
                if !newly_disabled.is_empty() {
                    plan.disabled_incompatible_mods = newly_disabled;
                }

                if let Some(ref renderer_lib) = plan.renderer_lib {
                    if let Some(dir) = std::path::Path::new(renderer_lib).parent() {
                        if runtime::is_mobileglues_dir(dir) {
                            let _ = runtime::ensure_mobileglues_config(dir);
                        }
                    }
                }

                let prev_len = plan.jvm_args.len();
                runtime::ensure_android_jvm_defaults(&mut plan.jvm_args);
                if plan.jvm_args.len() != prev_len || !plan.disabled_incompatible_mods.is_empty() {
                    let _ = atomic_write_json(&plan_path, &plan);
                }

                serde_json::to_value(plan).map_err(|e| e.to_string())
            }
            "import_runtime_archive" => {
                let kind = req_str(&payload, "kind")?;
                let path = req_str(&payload, "path")?;
                let name = payload.get("name").and_then(|v| v.as_str());
                runtime::import_runtime_archive(
                    &self.paths.runtimes_root,
                    kind,
                    std::path::Path::new(path),
                    name,
                )
            }
            "read_instance_log" => {
                let id = req_str(&payload, "instance_id")?;
                let tail = payload
                    .get("tail_lines")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(200) as usize;
                let log_path = self
                    .paths
                    .instance_dir(id)
                    .join("logs")
                    .join("android-latest.log");
                if !log_path.is_file() {
                    return Ok(json!({ "text": "", "unsupported_class_version": false }));
                }
                let raw = fs::read_to_string(&log_path).map_err(|e| e.to_string())?;
                let lines: Vec<&str> = raw.lines().collect();
                let start = lines.len().saturating_sub(tail);
                let tail_owned: Vec<String> =
                    lines[start..].iter().map(|s| (*s).to_string()).collect();
                let unsupported = mcw_runtime::detect_unsupported_class_version(&tail_owned);
                Ok(json!({
                    "text": tail_owned.join("\n"),
                    "unsupported_class_version": unsupported,
                }))
            }
            "check_android_update" => {
                let raw_channel = opt_str(&payload, "channel").unwrap_or_else(|| {
                    if APP_VERSION.contains('-') {
                        "beta".to_string()
                    } else {
                        "stable".to_string()
                    }
                });
                let ch_low = raw_channel.to_ascii_lowercase();
                let (channel_label, channel) = match ch_low.as_str() {
                    "stable" => ("stable", UpdateChannel::Stable),
                    "alpha" => ("alpha", UpdateChannel::Beta),
                    _ => ("beta", UpdateChannel::Beta),
                };
                let res = self.rt.block_on(async {
                    UpdateChecker::new()
                        .map_err(|e| e.to_string())?
                        .check(APP_VERSION, channel)
                        .await
                        .map_err(|e| e.to_string())
                })?;
                if let Some(latest) = res.latest {
                    Ok(json!({
                        "current_version": res.current_version,
                        "channel": channel_label,
                        "has_update": res.update_available,
                        "latest_version": latest.version,
                        "tag_name": latest.tag_name,
                        "release_notes": latest.notes,
                        "download_url": latest.download_url,
                        "asset_name": latest.asset_name,
                        "sha256": latest.sha256,
                        "html_url": latest.html_url,
                    }))
                } else {
                    Ok(json!({
                        "current_version": res.current_version,
                        "channel": channel_label,
                        "has_update": false,
                        "latest_version": Value::Null,
                        "tag_name": Value::Null,
                        "release_notes": "",
                        "download_url": Value::Null,
                        "asset_name": Value::Null,
                        "sha256": Value::Null,
                        "html_url": Value::Null,
                    }))
                }
            }
            "download_android_update" => {
                let url = req_str(&payload, "url")?;
                if !url.to_ascii_lowercase().starts_with("https://") {
                    return Err("Update URL must use https://".to_string());
                }
                let expected_sha256 = opt_str(&payload, "sha256");
                let updates_dir = self.paths.cache_root.join("updates");
                fs::create_dir_all(&updates_dir).map_err(|e| e.to_string())?;
                let tmp_path = updates_dir.join("download.tmp");
                let out_apk = updates_dir.join("mcw-launcher-update.apk");
                let req = DownloadRequest::new(url, &tmp_path);
                self.rt
                    .block_on(async { self.client.download_file(&req).await })
                    .map_err(|e| e.to_string())?;
                let final_path = finalize_downloaded_update_apk(
                    &tmp_path,
                    &out_apk,
                    url,
                    expected_sha256.as_deref(),
                )?;
                Ok(json!({ "path": final_path.to_string_lossy() }))
            }
            other => Err(format!("Unknown action '{other}'")),
        }
    }

    pub fn install_modpack_from_payload(
        &self,
        payload: &Value,
        progress: Arc<dyn ProgressSink>,
    ) -> Result<ModpackInstallReport, String> {
        let provider = req_str(payload, "provider")?.to_ascii_lowercase();
        let project_id = req_str(payload, "project_id")?;
        let slug = opt_str(payload, "slug");
        let version_id = opt_str(payload, "version_id");
        let include_beta = payload
            .get("include_beta")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let include_alpha = payload
            .get("include_alpha")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let name_override = opt_str(payload, "name");
        let game_version = opt_str(payload, "game_version");
        let loader = opt_loader(payload);

        let pack_dir = self.paths.cache_root.join("modpacks");
        fs::create_dir_all(&pack_dir).map_err(|e| e.to_string())?;

        let progress_cb = Arc::clone(&progress);
        let cb: ModpackProgressCallback = Arc::new(move |cur, tot, msg| {
            progress_cb.on_progress(ProgressEvent {
                stage: ProgressStage::DownloadingLibraries,
                message: msg,
                current: cur,
                total: tot.max(1),
            });
        });

        let report = match provider.as_str() {
            "modrinth" => {
                let cache = ApiCache::shared(&self.paths.cache_root.join("modrinth.sqlite")).ok();
                self.rt.block_on(async {
                    progress.on_progress(ProgressEvent {
                        stage: ProgressStage::DownloadingLibraries,
                        message: "Fetching Modrinth modpack versions...".to_string(),
                        current: 0,
                        total: 1,
                    });
                    let mr = ModrinthClient::new(cache).map_err(|e| e.to_string())?;
                    let version = if let Some(ref vid) = version_id {
                        mr.get_version(vid).await.map_err(|e| e.to_string())?
                    } else {
                        let mut versions = mr
                            .list_versions(project_id, loader.as_deref(), game_version.as_deref())
                            .await
                            .map_err(|e| e.to_string())?;
                        if versions.is_empty() && game_version.is_some() {
                            versions = mr
                                .list_versions(project_id, loader.as_deref(), None)
                                .await
                                .map_err(|e| e.to_string())?;
                        }
                        if versions.is_empty() && loader.is_some() {
                            versions = mr
                                .list_versions(project_id, None, None)
                                .await
                                .map_err(|e| e.to_string())?;
                        }
                        versions
                            .iter()
                            .find(|v| {
                                matches_release_channel(
                                    &v.version_type,
                                    include_beta,
                                    include_alpha,
                                )
                            })
                            .cloned()
                            .or_else(|| versions.into_iter().next())
                            .ok_or_else(|| {
                                format!("No downloadable version found for '{project_id}'")
                            })?
                    };
                    let file = version.primary_file().ok_or_else(|| {
                        format!("Modpack version '{}' has no files", version.name)
                    })?;
                    let archive_path = pack_dir.join(&file.filename);
                    progress.on_progress(ProgressEvent {
                        stage: ProgressStage::DownloadingLibraries,
                        message: format!("Downloading {}...", file.filename),
                        current: 0,
                        total: 1,
                    });
                    let req = DownloadRequest::new(&file.url, &archive_path)
                        .with_sha1(file.hashes.get("sha1").cloned())
                        .with_size(file.size);
                    self.client
                        .download_file(&req)
                        .await
                        .map_err(|e| e.to_string())?;
                    ModpackInstaller::install_from_archive_with_progress(
                        &self.paths,
                        &archive_path,
                        name_override.as_deref(),
                        &self.client,
                        None,
                        Some(cb),
                    )
                    .await
                    .map_err(|e| e.to_string())
                })?
            }
            "curseforge" => {
                let mod_id: u64 = project_id
                    .parse()
                    .map_err(|_| format!("Invalid CurseForge mod_id '{project_id}'"))?;
                let parsed_file_id: Option<u64> = match version_id {
                    Some(ref vid) => Some(
                        vid.parse()
                            .map_err(|_| format!("Invalid CurseForge file_id '{vid}'"))?,
                    ),
                    None => None,
                };
                let cache = ApiCache::shared(&self.paths.cache_root.join("curseforge.sqlite")).ok();
                self.rt.block_on(async {
                    progress.on_progress(ProgressEvent {
                        stage: ProgressStage::DownloadingLibraries,
                        message: "Fetching CurseForge modpack files...".to_string(),
                        current: 0,
                        total: 1,
                    });
                    let cf = CurseForgeClient::from_root(&self.paths.project_root, cache)
                        .map_err(|e| e.to_string())?;
                    let file = if let Some(file_id) = parsed_file_id {
                        let batch = cf
                            .get_files_batch(&[file_id])
                            .await
                            .map_err(|e| e.to_string())?;
                        batch
                            .into_iter()
                            .find(|f| f.id == file_id)
                            .ok_or_else(|| format!("CurseForge file {file_id} not found"))?
                    } else {
                        let mut files = cf
                            .get_mod_files(mod_id, game_version.as_deref(), loader.as_deref())
                            .await
                            .map_err(|e| e.to_string())?;
                        if files.is_empty() && game_version.is_some() {
                            files = cf
                                .get_mod_files(mod_id, None, loader.as_deref())
                                .await
                                .map_err(|e| e.to_string())?;
                        }
                        if files.is_empty() && loader.is_some() {
                            files = cf
                                .get_mod_files(mod_id, None, None)
                                .await
                                .map_err(|e| e.to_string())?;
                        }
                        files
                            .iter()
                            .find(|f| {
                                matches_release_channel(
                                    curseforge_channel_name(f.release_type),
                                    include_beta,
                                    include_alpha,
                                )
                            })
                            .cloned()
                            .or_else(|| files.into_iter().next())
                            .ok_or_else(|| {
                                format!("No downloadable file found for modpack {mod_id}")
                            })?
                    };
                    let url = file
                        .require_download_url(slug.as_deref())
                        .map_err(|e| e.to_string())?;
                    let archive_path = pack_dir.join(&file.file_name);
                    progress.on_progress(ProgressEvent {
                        stage: ProgressStage::DownloadingLibraries,
                        message: format!("Downloading {}...", file.file_name),
                        current: 0,
                        total: 1,
                    });
                    let req = DownloadRequest::new(url, &archive_path)
                        .with_sha1(file.sha1())
                        .with_size(file.file_length);
                    self.client
                        .download_file(&req)
                        .await
                        .map_err(|e| e.to_string())?;
                    let rep = ModpackInstaller::install_from_archive_with_progress(
                        &self.paths,
                        &archive_path,
                        name_override.as_deref(),
                        &self.client,
                        Some(&cf),
                        Some(cb),
                    )
                    .await
                    .map_err(|e| e.to_string())?;
                    let _ = CurseForgePackRegistry::set_origin_metadata(
                        &self.paths.instance_dir(&rep.instance_id),
                        mod_id,
                        slug.as_deref().unwrap_or(""),
                        file.id,
                        &file.file_name,
                    );
                    Ok::<ModpackInstallReport, String>(rep)
                })?
            }
            other => return Err(format!("Unsupported modpack provider '{other}'")),
        };

        let _ = runtime::disable_android_incompatible_mods(
            &self.paths.minecraft_dir(&report.instance_id).join("mods"),
        );

        progress.on_progress(ProgressEvent {
            stage: ProgressStage::Completed,
            message: format!("Installed {}", report.instance_id),
            current: 1,
            total: 1,
        });
        Ok(report)
    }

    pub fn prepare_instance(
        &self,
        instance_id: &str,
        progress: Arc<dyn ProgressSink>,
    ) -> Result<AndroidLaunchPlan, String> {
        self.prepare_instance_with_options(instance_id, false, progress)
    }

    pub fn prepare_instance_with_options(
        &self,
        instance_id: &str,
        prefer_latest_jre: bool,
        progress: Arc<dyn ProgressSink>,
    ) -> Result<AndroidLaunchPlan, String> {
        let (instance, mut settings) = InstanceStore::new(&self.paths)
            .get_instance(instance_id)
            .map_err(|e| e.to_string())?;
        let (safe_min, safe_max) = runtime::clamp_android_memory_mb(
            settings.min_memory,
            settings.max_memory,
            detect_total_memory_mb(),
        );
        settings.min_memory = safe_min;
        settings.max_memory = safe_max;

        let loader_low = instance.mod_loader.name.trim().to_ascii_lowercase();
        if !matches!(
            loader_low.as_str(),
            "vanilla" | "fabric" | "quilt" | "legacyfabric" | "legacy-fabric" | "legacy_fabric"
        ) {
            return Err(format!(
                "Loader '{}' is not supported in Android Alpha yet. Use Vanilla, Fabric, Quilt, or Legacy Fabric.",
                instance.mod_loader.name
            ));
        }

        let (auth, account_source) = match AccountStore::new(&self.paths)
            .active_account()
            .map_err(|e| e.to_string())?
        {
            Some(acc) => {
                let base_auth = OfflineAuth::authenticate(&acc.username)
                    .unwrap_or_else(|_| OfflineAuth::authenticate("Player").unwrap());
                // Never persist live Microsoft access tokens in android-launch-plan.json.
                let access_token = if acc.account_type == AccountSource::Microsoft {
                    MCW_RUNTIME_ACCESS_TOKEN_PLACEHOLDER.to_string()
                } else {
                    base_auth.access_token
                };
                let user_type = if acc.account_type == AccountSource::Microsoft {
                    "msa".to_string()
                } else {
                    base_auth.user_type
                };
                (
                    mcw_models::account::Authentication {
                        player_name: acc.username,
                        uuid: acc.uuid,
                        access_token,
                        user_type,
                        ..base_auth
                    },
                    acc.account_type,
                )
            }
            None => (
                OfflineAuth::authenticate("Player").map_err(|e| e.to_string())?,
                AccountSource::Offline,
            ),
        };

        let game_dir = self.paths.minecraft_dir(&instance.instance_id);
        fs::create_dir_all(&game_dir).map_err(|e| e.to_string())?;

        let plan = self.rt.block_on(async {
            progress.on_progress(ProgressEvent {
                stage: ProgressStage::FetchingManifest,
                message: format!("Fetching manifest for {}...", instance.version_id),
                current: 0,
                total: 1,
            });
            let manifest_svc = VersionManifestService::new(&self.paths, &self.client);
            let entry = manifest_svc
                .find_version(&instance.version_id, false)
                .await
                .map_err(|e| e.to_string())?;

            progress.on_progress(ProgressEvent {
                stage: ProgressStage::DownloadingMetadata,
                message: format!("Downloading metadata for {}...", entry.id),
                current: 0,
                total: 1,
            });
            let base_meta = manifest_svc
                .load_version_metadata(&entry)
                .await
                .map_err(|e| e.to_string())?;

            let client_art = base_meta
                .downloads
                .as_ref()
                .and_then(|d| d.client.as_ref())
                .ok_or_else(|| {
                    format!(
                        "Version '{}' is missing client download metadata",
                        base_meta.id
                    )
                })?;
            let client_jar = self.paths.client_jar(&base_meta.id);
            progress.on_progress(ProgressEvent {
                stage: ProgressStage::DownloadingClient,
                message: format!("Downloading client JAR ({})...", base_meta.id),
                current: 0,
                total: 1,
            });
            let client_req = DownloadRequest::new(&client_art.url, &client_jar)
                .with_sha1(client_art.sha1.clone())
                .with_size(client_art.size);
            self.client
                .download_file(&client_req)
                .await
                .map_err(|e| e.to_string())?;

            let metadata = if let Some(kind) = LoaderKind::parse(&instance.mod_loader.name) {
                progress.on_progress(ProgressEvent {
                    stage: ProgressStage::InstallingModLoader,
                    message: format!("Resolving {} loader...", kind.as_str()),
                    current: 0,
                    total: 1,
                });
                let clean_ver = instance.mod_loader.version.trim();
                let ver_arg = if clean_ver.is_empty() {
                    "latest"
                } else {
                    clean_ver
                };
                ModLoaderService::new(&self.paths, &self.client)
                    .install_and_merge(kind, &base_meta, ver_arg)
                    .await
                    .map_err(|e| e.to_string())?
            } else {
                base_meta
            };

            let metadata_java = metadata.java_version.as_ref().map(|j| j.major_version);
            let mut required_java_major =
                JavaMajorPolicy::required_for_minecraft(&base_jar_id(&metadata.id), metadata_java)
                    .map_err(|e| e.to_string())?;
            let mods_dir = game_dir.join("mods");
            let disabled_incompatible_mods = runtime::disable_android_incompatible_mods(&mods_dir);
            if mods_dir.is_dir() && !instance.mod_loader.is_vanilla() {
                let detected =
                    tokio::task::spawn_blocking(move || detect_mods_required_java(&mods_dir))
                        .await
                        .unwrap_or(8);
                required_java_major = required_java_major.max(detected);
            }

            let lib_mgr = LibraryManager::new(&self.paths, &self.client);
            let asset_mgr = AssetManager::new(&self.paths, &self.client);
            let ((), prepared_assets) = tokio::try_join!(
                lib_mgr.ensure_libraries(&metadata, Arc::clone(&progress)),
                asset_mgr.ensure_assets_for_instance(
                    &metadata,
                    Some(&game_dir),
                    Arc::clone(&progress),
                ),
            )
            .map_err(|e| e.to_string())?;

            let libraries_dir = self.paths.libraries_dir();
            let natives_dir = self.paths.natives_dir(&metadata.id);
            fs::create_dir_all(&natives_dir).map_err(|e| e.to_string())?;

            let native_lib_dir = self.native_lib_dir();
            let rt_status = runtime::scan_runtimes_with_native_dir(
                &self.paths.runtimes_root,
                native_lib_dir.as_deref(),
            );
            let selected_jre = runtime::select_best_jre_with_fallback(
                &rt_status.jres,
                required_java_major,
                prefer_latest_jre,
            );
            let selected_renderer = rt_status
                .renderers
                .iter()
                .find(|r| r.name.to_ascii_lowercase().contains("mobileglues"))
                .or_else(|| rt_status.renderers.first());

            let raw_classpath_str = ClasspathBuilder::build(&metadata, &client_jar, &libraries_dir);
            let sep = if cfg!(windows) { ';' } else { ':' };
            let raw_classpath: Vec<String> = raw_classpath_str
                .split(sep)
                .filter(|s| !s.is_empty())
                .map(String::from)
                .collect();
            let classpath =
                runtime::patch_classpath_for_android(raw_classpath, &rt_status.lwjgl.jar_paths);
            let classpath_str = classpath.join(&sep.to_string());

            let mut ctx_values = HashMap::new();
            ctx_values.insert("auth_player_name".to_string(), auth.player_name.clone());
            ctx_values.insert("version_name".to_string(), metadata.id.clone());
            ctx_values.insert(
                "game_directory".to_string(),
                game_dir.to_string_lossy().to_string(),
            );
            ctx_values.insert(
                "assets_root".to_string(),
                self.paths.assets_dir().to_string_lossy().to_string(),
            );
            ctx_values.insert(
                "game_assets".to_string(),
                prepared_assets
                    .game_assets_dir
                    .to_string_lossy()
                    .to_string(),
            );
            ctx_values.insert("assets_index_name".to_string(), prepared_assets.index_id);
            ctx_values.insert("auth_uuid".to_string(), auth.uuid.clone());
            ctx_values.insert("auth_access_token".to_string(), auth.access_token.clone());
            ctx_values.insert("auth_session".to_string(), "0".to_string());
            ctx_values.insert("auth_xuid".to_string(), auth.xuid.clone());
            ctx_values.insert("clientid".to_string(), auth.client_id.clone());
            ctx_values.insert("user_type".to_string(), auth.user_type.clone());
            ctx_values.insert(
                "version_type".to_string(),
                if metadata.version_type.is_empty() {
                    "release".to_string()
                } else {
                    metadata.version_type.clone()
                },
            );
            let natives_str = natives_dir.to_string_lossy().to_string();
            let game_dir_str = game_dir.to_string_lossy().to_string();
            let tmp_dir = self.paths.cache_root.join("tmp");
            fs::create_dir_all(&tmp_dir).map_err(|e| e.to_string())?;
            let tmp_dir_str = tmp_dir.to_string_lossy().to_string();
            ctx_values.insert("natives_directory".to_string(), natives_str.clone());
            ctx_values.insert("launcher_name".to_string(), LAUNCHER_NAME.to_string());
            ctx_values.insert("launcher_version".to_string(), APP_VERSION.to_string());
            ctx_values.insert("classpath".to_string(), classpath_str);
            ctx_values.insert(
                "library_directory".to_string(),
                libraries_dir.to_string_lossy().to_string(),
            );
            ctx_values.insert("classpath_separator".to_string(), sep.to_string());

            let (mut jvm_args, game_args) = ArgumentBuilder::build(
                &metadata,
                &ArgumentContext::new(ctx_values),
                &settings,
                &auth,
                account_source,
            );
            let native_lib_dir_str = native_lib_dir
                .as_ref()
                .map(|p| p.to_string_lossy().into_owned());
            let (env_vars, android_jvm_args) = runtime::build_android_launch_env(
                selected_jre,
                selected_renderer,
                &rt_status.lwjgl,
                &natives_str,
                &game_dir_str,
                &tmp_dir_str,
                native_lib_dir_str.as_deref(),
            );
            if let Some(r) = selected_renderer {
                let rdir = std::path::Path::new(&r.lib_dir);
                if r.name.to_ascii_lowercase().contains("mobileglues")
                    || runtime::is_mobileglues_dir(rdir)
                {
                    let _ = runtime::ensure_mobileglues_config(rdir);
                }
            }
            // Strip Mojang's desktop -Djava.library.path and append Android's args last so
            // app_native_lib_dir, MobileGlues, and McwGlfwNative always take precedence.
            jvm_args.retain(|a| !a.starts_with("-Djava.library.path="));
            jvm_args.extend(android_jvm_args);
            let merged_jvm = jvm_args;

            Ok::<AndroidLaunchPlan, String>(AndroidLaunchPlan {
                version_id: metadata.id,
                main_class: metadata.main_class,
                working_dir: game_dir_str,
                natives_dir: natives_str,
                required_java_major,
                classpath,
                jvm_args: merged_jvm,
                game_args,
                android_runtime_ready: selected_jre.is_some()
                    && selected_renderer.is_some()
                    && rt_status.lwjgl.installed,
                jre_dir: selected_jre.map(|j| j.root_dir.clone()),
                libjli_path: selected_jre.map(|j| j.libjli_path.clone()),
                renderer_lib: selected_renderer.map(|r| r.lib_path.clone()),
                lwjgl_ready: rt_status.lwjgl.installed,
                env_vars,
                disabled_incompatible_mods,
            })
        })?;

        atomic_write_json(&self.plan_path(&instance.instance_id), &plan)
            .map_err(|e| e.to_string())?;
        progress.on_progress(ProgressEvent {
            stage: ProgressStage::Completed,
            message: "Ready to play".to_string(),
            current: 1,
            total: 1,
        });
        Ok(plan)
    }
}

fn base_jar_id(id: &str) -> String {
    id.to_string()
}

struct JniProgressSink {
    jvm: JavaVM,
    callback: GlobalRef,
    last_state: Mutex<(String, Instant)>,
}

impl ProgressSink for JniProgressSink {
    fn on_progress(&self, event: ProgressEvent) {
        let stage = format!("{:?}", event.stage);
        let done = event.total > 0 && event.current >= event.total;
        if let Ok(mut guard) = self.last_state.lock() {
            let now = Instant::now();
            if guard.0 == stage && !done && now.duration_since(guard.1) < Duration::from_millis(80)
            {
                return;
            }
            guard.0 = stage.clone();
            guard.1 = now;
        }
        let Ok(mut env) = self.jvm.attach_current_thread() else {
            return;
        };
        let _ = env.with_local_frame(8, |env| -> jni::errors::Result<()> {
            let j_stage = env.new_string(&stage)?;
            let j_msg = env.new_string(&event.message)?;
            let _ = env.call_method(
                self.callback.as_obj(),
                "onProgress",
                "(Ljava/lang/String;Ljava/lang/String;JJ)V",
                &[
                    JValue::Object(&j_stage),
                    JValue::Object(&j_msg),
                    JValue::Long(event.current as i64),
                    JValue::Long(event.total as i64),
                ],
            );
            if env.exception_check().unwrap_or(false) {
                let _ = env.exception_clear();
            }
            Ok(())
        });
    }
}

fn read_jstring(env: &mut JNIEnv<'_>, s: &JString<'_>) -> Result<String, String> {
    env.get_string(s)
        .map(|j| j.into())
        .map_err(|e| format!("Invalid JNI string: {e}"))
}

fn make_jstring<'local>(env: &mut JNIEnv<'local>, text: &str) -> JString<'local> {
    env.new_string(text).unwrap_or_default()
}

fn get_core() -> Result<Arc<McwAndroidCore>, String> {
    let guard = core_slot()
        .lock()
        .map_err(|_| "Core mutex poisoned".to_string())?;
    guard
        .as_ref()
        .map(Arc::clone)
        .ok_or_else(|| "McwNative.init() has not been called".to_string())
}

#[no_mangle]
#[allow(non_snake_case)]
pub extern "system" fn Java_com_mcw_launcher_core_McwNative_init<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    root_path: JString<'local>,
) -> JString<'local> {
    let res = (|| -> Result<Value, String> {
        let root = read_jstring(&mut env, &root_path)?;
        let core = Arc::new(McwAndroidCore::new(PathBuf::from(&root))?);
        let mut guard = core_slot()
            .lock()
            .map_err(|_| "Core mutex poisoned".to_string())?;
        *guard = Some(core);
        Ok(json!({ "root": root, "app_version": APP_VERSION }))
    })();
    let out = match res {
        Ok(v) => ok_json(v),
        Err(e) => err_json(e),
    };
    make_jstring(&mut env, &out)
}

#[no_mangle]
#[allow(non_snake_case)]
pub extern "system" fn Java_com_mcw_launcher_core_McwNative_call<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    action: JString<'local>,
    payload: JString<'local>,
) -> JString<'local> {
    let out = (|| -> Result<String, String> {
        let act = read_jstring(&mut env, &action)?;
        let pay = read_jstring(&mut env, &payload)?;
        let core = get_core()?;
        Ok(core.dispatch(&act, &pay))
    })()
    .unwrap_or_else(err_json);
    make_jstring(&mut env, &out)
}

#[no_mangle]
#[allow(non_snake_case)]
pub extern "system" fn Java_com_mcw_launcher_core_McwNative_prepareInstance<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    instance_id: JString<'local>,
    callback: JObject<'local>,
) -> JString<'local> {
    let out = (|| -> Result<String, String> {
        let id = read_jstring(&mut env, &instance_id)?;
        let core = get_core()?;
        let sink: Arc<dyn ProgressSink> = if callback.is_null() {
            Arc::new(NoopProgressSink)
        } else {
            let jvm = env.get_java_vm().map_err(|e| e.to_string())?;
            let global = env.new_global_ref(callback).map_err(|e| e.to_string())?;
            Arc::new(JniProgressSink {
                jvm,
                callback: global,
                last_state: Mutex::new((String::new(), Instant::now())),
            })
        };
        let plan = core.prepare_instance(&id, sink)?;
        Ok(ok_json(plan))
    })()
    .unwrap_or_else(err_json);
    make_jstring(&mut env, &out)
}

#[no_mangle]
#[allow(non_snake_case)]
pub extern "system" fn Java_com_mcw_launcher_core_McwNative_installModpack<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    payload: JString<'local>,
    callback: JObject<'local>,
) -> JString<'local> {
    let out = (|| -> Result<String, String> {
        let raw = read_jstring(&mut env, &payload)?;
        let val: Value =
            serde_json::from_str(&raw).map_err(|e| format!("Invalid JSON payload: {e}"))?;
        let core = get_core()?;
        let sink: Arc<dyn ProgressSink> = if callback.is_null() {
            Arc::new(NoopProgressSink)
        } else {
            let jvm = env.get_java_vm().map_err(|e| e.to_string())?;
            let global = env.new_global_ref(callback).map_err(|e| e.to_string())?;
            Arc::new(JniProgressSink {
                jvm,
                callback: global,
                last_state: Mutex::new((String::new(), Instant::now())),
            })
        };
        let report = core.install_modpack_from_payload(&val, sink)?;
        Ok(ok_json(report))
    })()
    .unwrap_or_else(err_json);
    make_jstring(&mut env, &out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn parse(raw: &str) -> Value {
        serde_json::from_str(raw).unwrap()
    }

    #[test]
    fn core_initializes_and_reports_system_info() {
        let dir = tempdir().unwrap();
        let core = McwAndroidCore::new(dir.path().to_path_buf()).unwrap();
        let resp = parse(&core.dispatch("system_info", "{}"));
        assert_eq!(resp["ok"], true);
        assert!(resp["data"]["total_memory_mb"].as_u64().unwrap() >= 512);
        assert_eq!(resp["data"]["app_version"], APP_VERSION);
    }

    #[test]
    fn offline_account_crud_and_validation() {
        let dir = tempdir().unwrap();
        let core = McwAndroidCore::new(dir.path().to_path_buf()).unwrap();

        let bad = parse(&core.dispatch("add_offline_account", r#"{"username":"   "}"#));
        assert_eq!(bad["ok"], false);

        let added = parse(&core.dispatch("add_offline_account", r#"{"username":"Steve"}"#));
        assert_eq!(added["ok"], true);
        let uuid = added["data"]["uuid"].as_str().unwrap().to_string();

        let list = parse(&core.dispatch("list_accounts", "{}"));
        assert_eq!(list["data"].as_array().unwrap().len(), 1);

        let switched =
            parse(&core.dispatch("set_active_account", &json!({ "uuid": uuid }).to_string()));
        assert_eq!(switched["ok"], true);

        let removed = parse(&core.dispatch("remove_account", &json!({ "uuid": uuid }).to_string()));
        assert_eq!(removed["ok"], true);
        assert!(parse(&core.dispatch("list_accounts", "{}"))["data"]
            .as_array()
            .unwrap()
            .is_empty());
    }

    #[test]
    fn instance_crud_and_mod_toggle_delete() {
        let dir = tempdir().unwrap();
        let core = McwAndroidCore::new(dir.path().to_path_buf()).unwrap();

        let created = parse(&core.dispatch(
            "create_instance",
            r#"{"name":"Survival","version_id":"1.21.4","loader":"fabric","loader_version":"latest"}"#,
        ));
        assert_eq!(created["ok"], true);
        assert_eq!(created["data"]["instance_id"], "Survival");

        let plan = parse(&core.dispatch("get_launch_plan", r#"{"instance_id":"Survival"}"#));
        assert_eq!(plan["ok"], true);
        assert!(plan["data"].is_null());

        let mods_dir = core.paths.minecraft_dir("Survival").join("mods");
        fs::create_dir_all(&mods_dir).unwrap();
        fs::write(mods_dir.join("test-mod.jar"), b"stub").unwrap();

        let toggle_off = parse(&core.dispatch(
            "toggle_mod",
            r#"{"instance_id":"Survival","file_name":"test-mod.jar","enable":false}"#,
        ));
        assert_eq!(toggle_off["ok"], true);
        assert!(mods_dir.join("test-mod.jar.disabled").is_file());

        let del_mod = parse(&core.dispatch(
            "delete_mod",
            r#"{"instance_id":"Survival","file_name":"test-mod.jar.disabled"}"#,
        ));
        assert_eq!(del_mod["ok"], true);
        assert!(!mods_dir.join("test-mod.jar.disabled").exists());

        let del_inst = parse(&core.dispatch("delete_instance", r#"{"instance_id":"Survival"}"#));
        assert_eq!(del_inst["ok"], true);
        assert!(parse(&core.dispatch("list_instances", "{}"))["data"]
            .as_array()
            .unwrap()
            .is_empty());
    }

    #[test]
    fn unknown_action_returns_error_envelope() {
        let dir = tempdir().unwrap();
        let core = McwAndroidCore::new(dir.path().to_path_buf()).unwrap();
        let resp = parse(&core.dispatch("does_not_exist", "{}"));
        assert_eq!(resp["ok"], false);
        assert!(resp["error"].as_str().unwrap().contains("does_not_exist"));
    }

    #[test]
    fn resolves_offline_play_auth_and_detects_class_version_error_in_log() {
        let dir = tempdir().unwrap();
        let core = McwAndroidCore::new(dir.path().to_path_buf()).unwrap();

        let fallback = parse(&core.dispatch("resolve_play_auth", "{}"));
        assert_eq!(fallback["ok"], true);
        assert_eq!(fallback["data"]["player_name"], "Player");

        core.dispatch("add_offline_account", r#"{"username":"Alex"}"#);
        let alex = parse(&core.dispatch("resolve_play_auth", "{}"));
        assert_eq!(alex["data"]["player_name"], "Alex");
        assert_eq!(alex["data"]["access_token"], "0");

        let log_dir = core.paths.instance_dir("AlphaTest").join("logs");
        fs::create_dir_all(&log_dir).unwrap();
        fs::write(
            log_dir.join("android-latest.log"),
            "java.lang.UnsupportedClassVersionError: compiled by a more recent version of the Java Runtime\n",
        )
        .unwrap();
        let log_resp = parse(&core.dispatch("read_instance_log", r#"{"instance_id":"AlphaTest"}"#));
        assert_eq!(log_resp["ok"], true);
        assert_eq!(log_resp["data"]["unsupported_class_version"], true);
    }

    #[test]
    fn validates_alpha_loaders_and_rejects_forge_before_network() {
        let dir = tempdir().unwrap();
        let core = McwAndroidCore::new(dir.path().to_path_buf()).unwrap();
        for loader in ["vanilla", "fabric", "quilt", "legacyfabric"] {
            let name = format!("Inst-{loader}");
            let r = parse(&core.dispatch(
                "create_instance",
                &json!({ "name": name, "version_id": "1.20.4", "loader": loader }).to_string(),
            ));
            assert_eq!(r["ok"], true);
        }
        core.dispatch(
            "create_instance",
            r#"{"name":"ForgePack","version_id":"1.20.1","loader":"forge"}"#,
        );
        let err = parse(&core.dispatch("prepare_instance", r#"{"instance_id":"ForgePack"}"#));
        assert_eq!(err["ok"], false);
        assert!(err["error"].as_str().unwrap().contains("Android Alpha"));
    }

    #[test]
    fn validates_modpack_provider_and_curseforge_key_actions() {
        let dir = tempdir().unwrap();
        let core = McwAndroidCore::new(dir.path().to_path_buf()).unwrap();

        let bad_search = parse(&core.dispatch("search_modpacks", r#"{"provider":"unknown"}"#));
        assert_eq!(bad_search["ok"], false);
        assert!(bad_search["error"]
            .as_str()
            .unwrap()
            .contains("Unsupported modpack provider"));

        let bad_install = parse(&core.dispatch(
            "install_modpack",
            r#"{"provider":"unknown","project_id":"abc"}"#,
        ));
        assert_eq!(bad_install["ok"], false);
        assert!(bad_install["error"]
            .as_str()
            .unwrap()
            .contains("Unsupported modpack provider"));

        let bad_cf_id = parse(&core.dispatch(
            "install_modpack",
            r#"{"provider":"curseforge","project_id":"not-a-number"}"#,
        ));
        assert_eq!(bad_cf_id["ok"], false);
        assert!(bad_cf_id["error"]
            .as_str()
            .unwrap()
            .contains("Invalid CurseForge mod_id"));

        let saved = parse(&core.dispatch(
            "set_curseforge_api_key",
            r#"{"api_key":"test-custom-cf-key"}"#,
        ));
        assert_eq!(saved["ok"], true);
        assert_eq!(saved["data"]["configured"], true);
        assert_eq!(saved["data"]["has_custom"], true);

        let status = parse(&core.dispatch("curseforge_key_status", "{}"));
        assert_eq!(status["ok"], true);
        assert_eq!(status["data"]["configured"], true);
        assert_eq!(status["data"]["has_custom"], true);

        let cleared = parse(&core.dispatch("set_curseforge_api_key", r#"{"api_key":""}"#));
        assert_eq!(cleared["ok"], true);
        assert_eq!(cleared["data"]["has_custom"], false);
    }

    #[test]
    fn filters_modpack_channels_and_validates_version_picker_args() {
        assert_eq!(normalize_channel("Release"), "release");
        assert_eq!(normalize_channel("BETA"), "beta");
        assert_eq!(normalize_channel("alpha"), "alpha");
        assert_eq!(normalize_channel("unknown"), "release");

        assert_eq!(curseforge_channel_name(1), "release");
        assert_eq!(curseforge_channel_name(2), "beta");
        assert_eq!(curseforge_channel_name(3), "alpha");

        assert!(matches_release_channel("release", false, false));
        assert!(!matches_release_channel("beta", false, false));
        assert!(matches_release_channel("beta", true, false));
        assert!(!matches_release_channel("alpha", true, false));
        assert!(matches_release_channel("alpha", false, true));

        let (mcs, loaders) = split_cf_game_versions(&[
            "1.21.1".to_string(),
            "Fabric".to_string(),
            "Client".to_string(),
            "1.21.1".to_string(),
            "Quilt".to_string(),
        ]);
        assert_eq!(mcs, vec!["1.21.1"]);
        assert_eq!(loaders, vec!["fabric", "quilt"]);

        let dir = tempdir().unwrap();
        let core = McwAndroidCore::new(dir.path().to_path_buf()).unwrap();

        let bad_provider = parse(&core.dispatch(
            "list_modpack_versions",
            r#"{"provider":"ftb","project_id":"123"}"#,
        ));
        assert_eq!(bad_provider["ok"], false);
        assert!(bad_provider["error"]
            .as_str()
            .unwrap()
            .contains("Unsupported modpack provider"));

        let bad_cf_mod = parse(&core.dispatch(
            "list_modpack_versions",
            r#"{"provider":"curseforge","project_id":"not-num"}"#,
        ));
        assert_eq!(bad_cf_mod["ok"], false);
        assert!(bad_cf_mod["error"]
            .as_str()
            .unwrap()
            .contains("Invalid CurseForge mod_id"));

        let bad_cf_file = parse(&core.dispatch(
            "install_modpack",
            r#"{"provider":"curseforge","project_id":"12345","version_id":"bad-file"}"#,
        ));
        assert_eq!(bad_cf_file["ok"], false);
        assert!(bad_cf_file["error"]
            .as_str()
            .unwrap()
            .contains("Invalid CurseForge file_id"));
    }

    #[test]
    fn preflight_play_patches_old_plan_disables_ixeris_and_provisions_mobileglues() {
        let dir = tempdir().unwrap();
        let core = McwAndroidCore::new(dir.path().to_path_buf()).unwrap();

        let created = parse(&core.dispatch(
            "create_instance",
            r#"{"name":"FO","version_id":"1.21.11","loader":"fabric","loader_version":"latest"}"#,
        ));
        assert_eq!(created["ok"], true);

        let missing = parse(&core.dispatch("preflight_play", r#"{"instance_id":"FO"}"#));
        assert_eq!(missing["ok"], true);
        assert!(missing["data"].is_null());

        let mg_dir = core
            .paths
            .runtimes_root
            .join("android/renderers/mobileglues");
        fs::create_dir_all(&mg_dir).unwrap();
        let mg_lib = mg_dir.join("libmobileglues.so");
        fs::write(&mg_lib, b"elf").unwrap();

        let old_plan = AndroidLaunchPlan {
            version_id: "1.21.11".to_string(),
            main_class: "net.fabricmc.loader.impl.launch.knot.KnotClient".to_string(),
            working_dir: core.paths.minecraft_dir("FO").to_string_lossy().to_string(),
            natives_dir: "/tmp/n".to_string(),
            required_java_major: 21,
            classpath: vec![],
            jvm_args: vec!["-Xmx2048M".to_string()],
            game_args: vec![],
            android_runtime_ready: true,
            jre_dir: None,
            libjli_path: None,
            renderer_lib: Some(mg_lib.to_string_lossy().to_string()),
            lwjgl_ready: true,
            env_vars: vec![],
            disabled_incompatible_mods: vec![],
        };
        atomic_write_json(&core.plan_path("FO"), &old_plan).unwrap();

        let mods_dir = core.paths.minecraft_dir("FO").join("mods");
        fs::create_dir_all(&mods_dir).unwrap();
        fs::write(mods_dir.join("ixeris-4.6.5+1.21.11-fabric.jar"), b"stub").unwrap();

        let res = parse(&core.dispatch("preflight_play", r#"{"instance_id":"FO"}"#));
        assert_eq!(res["ok"], true);
        let jvm_args: Vec<String> = res["data"]["jvm_args"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect();
        assert!(jvm_args.contains(&"-Djava.awt.headless=true".to_string()));
        assert!(jvm_args.contains(&"-Dorg.lwjgl.system.allocator=system".to_string()));
        assert_eq!(
            res["data"]["disabled_incompatible_mods"],
            json!(["ixeris-4.6.5+1.21.11-fabric.jar"])
        );
        assert!(mods_dir
            .join("ixeris-4.6.5+1.21.11-fabric.jar.disabled")
            .is_file());
        assert!(mg_dir.join("config.json").is_file());

        let get_mg = parse(&core.dispatch("get_mobileglues_config", "{}"));
        assert_eq!(get_mg["ok"], true);
        assert_eq!(get_mg["data"]["installed"], true);
        assert_eq!(get_mg["data"]["config"]["max_glsl_cache_size"], 128);

        let save_mg = parse(&core.dispatch(
            "save_mobileglues_config",
            r#"{"enable_ext_compute_shader":true,"max_glsl_cache_size":256,"custom_gl_version":43,"enable_no_error":2}"#,
        ));
        assert_eq!(save_mg["ok"], true);
        assert_eq!(save_mg["data"]["enable_ext_compute_shader"], true);
        assert_eq!(save_mg["data"]["max_glsl_cache_size"], 256);
    }

    #[test]
    fn instance_settings_rename_and_clone_roundtrip() {
        let dir = tempdir().unwrap();
        let core = McwAndroidCore::new(dir.path().to_path_buf()).unwrap();
        let created = parse(&core.dispatch(
            "create_instance",
            r#"{"name":"Base","version_id":"1.21.4","loader":"vanilla"}"#,
        ));
        assert_eq!(created["ok"], true);

        let saved = parse(&core.dispatch(
            "save_instance_settings",
            r#"{"instance_id":"Base","min_memory":768,"max_memory":2048,"jvm_arguments":["-XX:+UseG1GC"]}"#,
        ));
        assert_eq!(saved["ok"], true);
        assert_eq!(saved["data"]["min_memory"], 768);
        assert_eq!(saved["data"]["max_memory"], 2048);

        let loaded = parse(&core.dispatch("get_instance_settings", r#"{"instance_id":"Base"}"#));
        assert_eq!(loaded["ok"], true);
        assert_eq!(loaded["data"]["jvm_arguments"], json!(["-XX:+UseG1GC"]));
        assert!(loaded["data"]["safe_max_memory_mb"].as_u64().unwrap() >= 512);

        let cloned = parse(&core.dispatch(
            "clone_instance",
            r#"{"instance_id":"Base","new_name":"Base Copy","include_saves":false}"#,
        ));
        assert_eq!(cloned["ok"], true);
        assert_eq!(cloned["data"]["instance_id"], "Base Copy");

        let renamed = parse(&core.dispatch(
            "rename_instance",
            r#"{"instance_id":"Base","new_name":"Main"}"#,
        ));
        assert_eq!(renamed["ok"], true);
        assert_eq!(renamed["data"]["instance_id"], "Main");
    }

    #[test]
    fn imports_local_mod_and_exports_mcwpack_backup() {
        let dir = tempdir().unwrap();
        let core = McwAndroidCore::new(dir.path().to_path_buf()).unwrap();

        let created = parse(&core.dispatch(
            "create_instance",
            r#"{"name":"BackupTest","version_id":"1.21.4","loader":"fabric","loader_version":"latest"}"#,
        ));
        assert_eq!(created["ok"], true);

        let saves_dir = core.paths.minecraft_dir("BackupTest").join("saves/World1");
        fs::create_dir_all(&saves_dir).unwrap();
        fs::write(saves_dir.join("level.dat"), b"world-data").unwrap();

        let bad_mod = dir.path().join("notes.txt");
        fs::write(&bad_mod, b"not a jar").unwrap();
        let bad_resp = parse(
            &core.dispatch(
                "import_local_mod",
                &json!({
                    "instance_id": "BackupTest",
                    "path": bad_mod.to_string_lossy(),
                })
                .to_string(),
            ),
        );
        assert_eq!(bad_resp["ok"], false);

        let stub_mod = dir.path().join("manual-mod.jar");
        fs::write(&stub_mod, b"jar-stub").unwrap();
        let mod_resp = parse(
            &core.dispatch(
                "import_local_mod",
                &json!({
                    "instance_id": "BackupTest",
                    "path": stub_mod.to_string_lossy(),
                })
                .to_string(),
            ),
        );
        assert_eq!(mod_resp["ok"], true);
        assert!(core
            .paths
            .minecraft_dir("BackupTest")
            .join("mods/manual-mod.jar")
            .is_file());

        let pack_out = dir.path().join("backup.mcwpack");
        let exp = parse(
            &core.dispatch(
                "export_instance_mcwpack",
                &json!({
                    "instance_id": "BackupTest",
                    "output_path": pack_out.to_string_lossy(),
                    "include_saves": true,
                })
                .to_string(),
            ),
        );
        assert_eq!(exp["ok"], true);
        assert!(pack_out.is_file());

        let zf = fs::File::open(&pack_out).unwrap();
        let mut archive = zip::ZipArchive::new(zf).unwrap();
        assert!(archive.by_name("mcw_package.json").is_ok());
        drop(archive);

        let imp = parse(
            &core.dispatch(
                "import_local_modpack",
                &json!({
                    "path": pack_out.to_string_lossy(),
                    "name": "RestoredWorld",
                })
                .to_string(),
            ),
        );
        assert_eq!(imp["ok"], true);
        let restored_mc = core.paths.minecraft_dir("RestoredWorld");
        assert!(restored_mc.join("mods/manual-mod.jar").is_file());
        assert!(restored_mc.join("saves/World1/level.dat").is_file());
    }

    #[test]
    fn validates_content_kind_provider_and_lists_deletes_packs() {
        let dir = tempdir().unwrap();
        let core = McwAndroidCore::new(dir.path().to_path_buf()).unwrap();
        core.dispatch(
            "create_instance",
            r#"{"name":"PacksTest","version_id":"1.21.4","loader":"fabric"}"#,
        );

        let bad_kind = parse(&core.dispatch(
            "search_content",
            r#"{"provider":"modrinth","kind":"plugin","query":"abc"}"#,
        ));
        assert_eq!(bad_kind["ok"], false);
        assert!(bad_kind["error"]
            .as_str()
            .unwrap()
            .contains("Unsupported content kind"));

        let bad_provider = parse(&core.dispatch(
            "search_content",
            r#"{"provider":"ftb","kind":"mod","query":"abc"}"#,
        ));
        assert_eq!(bad_provider["ok"], false);
        assert!(bad_provider["error"]
            .as_str()
            .unwrap()
            .contains("Unsupported content provider"));

        let mc = core.paths.minecraft_dir("PacksTest");
        fs::create_dir_all(mc.join("resourcepacks")).unwrap();
        fs::create_dir_all(mc.join("shaderpacks")).unwrap();
        fs::write(mc.join("resourcepacks/pack.zip"), b"rp").unwrap();
        fs::write(mc.join("shaderpacks/shader.zip"), b"sh").unwrap();

        let rp_list = parse(&core.dispatch(
            "list_content_packs",
            r#"{"instance_id":"PacksTest","kind":"resourcepack"}"#,
        ));
        assert_eq!(rp_list["ok"], true);
        assert_eq!(rp_list["data"][0]["file_name"], "pack.zip");

        let sh_list = parse(&core.dispatch(
            "list_content_packs",
            r#"{"instance_id":"PacksTest","kind":"shader"}"#,
        ));
        assert_eq!(sh_list["ok"], true);
        assert_eq!(sh_list["data"][0]["file_name"], "shader.zip");

        let traversal = parse(&core.dispatch(
            "delete_content_pack",
            r#"{"instance_id":"PacksTest","kind":"resourcepack","file_name":"../evil.zip"}"#,
        ));
        assert_eq!(traversal["ok"], false);

        let del_rp = parse(&core.dispatch(
            "delete_content_pack",
            r#"{"instance_id":"PacksTest","kind":"resourcepack","file_name":"pack.zip"}"#,
        ));
        assert_eq!(del_rp["ok"], true);
        assert!(!mc.join("resourcepacks/pack.zip").exists());

        let del_sh = parse(&core.dispatch(
            "delete_content_pack",
            r#"{"instance_id":"PacksTest","kind":"shader","file_name":"shader.zip"}"#,
        ));
        assert_eq!(del_sh["ok"], true);
        assert!(!mc.join("shaderpacks/shader.zip").exists());
    }

    #[test]
    fn rejects_invalid_update_url_and_handles_channels() {
        use std::io::Write;
        let dir = tempdir().unwrap();
        let core = McwAndroidCore::new(dir.path().to_path_buf()).unwrap();

        let bad_http = parse(&core.dispatch(
            "download_android_update",
            r#"{"url":"http://example.com/update.apk"}"#,
        ));
        assert_eq!(bad_http["ok"], false);
        assert!(bad_http["error"].as_str().unwrap().contains("https://"));

        let bad_file = parse(&core.dispatch(
            "download_android_update",
            r#"{"url":"file:///tmp/evil.apk"}"#,
        ));
        assert_eq!(bad_file["ok"], false);

        // Build synthetic update .zip containing an .apk
        let zip_tmp = dir.path().join("dl.zip.tmp");
        let out_apk = dir.path().join("out.apk");
        {
            let f = fs::File::create(&zip_tmp).unwrap();
            let mut z = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default();
            z.start_file("mcw-launcher-android-arm64-v8a.apk", opts)
                .unwrap();
            z.write_all(b"apk-bytes").unwrap();
            z.finish().unwrap();
        }
        let bad_hash = finalize_downloaded_update_apk(
            &zip_tmp,
            &out_apk,
            "https://example.com/update.zip",
            Some("0000000000000000000000000000000000000000000000000000000000000000"),
        );
        assert!(bad_hash.is_err());
        assert!(!zip_tmp.exists());

        // Re-create zip and verify extraction succeeds with matching SHA-256
        {
            let f = fs::File::create(&zip_tmp).unwrap();
            let mut z = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default();
            z.start_file("mcw-launcher-android-arm64-v8a.apk", opts)
                .unwrap();
            z.write_all(b"apk-bytes").unwrap();
            z.finish().unwrap();
        }
        let hash = sha256_file_hex(&zip_tmp).unwrap();
        let ok_zip = finalize_downloaded_update_apk(
            &zip_tmp,
            &out_apk,
            "https://example.com/update.zip",
            Some(&hash),
        );
        assert!(ok_zip.is_ok());
        assert_eq!(fs::read(&out_apk).unwrap(), b"apk-bytes");

        // Verify a direct .apk (also zip container, no nested .apk) is moved intact
        let apk_tmp = dir.path().join("direct.apk.tmp");
        let direct_out = dir.path().join("direct.apk");
        {
            let f = fs::File::create(&apk_tmp).unwrap();
            let mut z = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default();
            z.start_file("AndroidManifest.xml", opts).unwrap();
            z.write_all(b"manifest").unwrap();
            z.finish().unwrap();
        }
        let expected_bytes = fs::read(&apk_tmp).unwrap();
        let ok_apk = finalize_downloaded_update_apk(
            &apk_tmp,
            &direct_out,
            "https://example.com/app.apk",
            None,
        );
        assert!(ok_apk.is_ok());
        assert_eq!(fs::read(&direct_out).unwrap(), expected_bytes);
    }
}
