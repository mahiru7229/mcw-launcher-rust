use crate::arguments::{ArgumentBuilder, ArgumentContext};
use crate::assets::AssetManager;
use crate::classpath::ClasspathBuilder;
use crate::forge::{ForgeFamily, ForgeLoaderService};
use crate::legacy_libloader::LegacyLibLoaderManager;
use crate::libraries::LibraryManager;
use crate::manifest::VersionManifestService;
use crate::modloader::{LoaderKind, ModLoaderService};
use crate::optifine::OptiFineManager;
use crate::prism_patch::{merge_jarmods, PrismPatchSet, ResolvedMainJar};
use crate::{MinecraftError, Result};
use mcw_models::account::{AccountSource, Authentication};
use mcw_models::instance::{Instance, InstanceSettings};
use mcw_models::progress::{ProgressEvent, ProgressSink, ProgressStage};
use mcw_models::{APP_VERSION, LAUNCHER_NAME};
use mcw_net::{DownloadClient, DownloadRequest};
use mcw_runtime::{
    detect_mods_required_java, JavaInstallation, JavaMajorPolicy, JavaProvisioner, JavaResolver,
    LaunchSpec,
};
use mcw_storage::LauncherPaths;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct PreparedLaunch {
    pub version_id: String,
    pub java: JavaInstallation,
    pub metadata: mcw_models::minecraft::VersionMetadata,
    pub spec: LaunchSpec,
}

pub struct VanillaLaunchPipeline<'a> {
    paths: &'a LauncherPaths,
    client: &'a DownloadClient,
}

impl<'a> VanillaLaunchPipeline<'a> {
    pub fn new(paths: &'a LauncherPaths, client: &'a DownloadClient) -> Self {
        Self { paths, client }
    }

    pub async fn prepare(
        &self,
        instance: &Instance,
        settings: &InstanceSettings,
        auth: &Authentication,
        account_source: AccountSource,
        progress: Arc<dyn ProgressSink>,
    ) -> Result<PreparedLaunch> {
        // 0. Load optional Prism/MultiMC patches (`mmc-pack.json`, `patches/*.json`, `jarmods/`)
        let instance_dir = self.paths.instance_dir(&instance.instance_id);
        let patch_set = PrismPatchSet::load(&instance_dir)?;

        // 1. Fetch manifest & version metadata (with standalone fallback for custom BTA/patched packs)
        progress.on_progress(ProgressEvent {
            stage: ProgressStage::FetchingManifest,
            message: format!("Fetching Mojang manifest for {}...", instance.version_id),
            current: 0,
            total: 1,
        });
        let manifest_svc = VersionManifestService::new(self.paths, self.client);
        let base_metadata = match manifest_svc.find_version(&instance.version_id, false).await {
            Ok(entry) => {
                progress.on_progress(ProgressEvent {
                    stage: ProgressStage::DownloadingMetadata,
                    message: format!("Downloading metadata for {}...", entry.id),
                    current: 0,
                    total: 1,
                });
                let mojang_meta = manifest_svc.load_version_metadata(&entry).await?;
                if patch_set.has_patches() {
                    patch_set.apply_to(Some(mojang_meta), &entry.id)?
                } else {
                    mojang_meta
                }
            }
            Err(_) if patch_set.has_patches() => patch_set.apply_to(None, &instance.version_id)?,
            Err(err) => return Err(err),
        };
        let base_version_id = base_metadata.id.clone();

        // 2. Download base client JAR (or use custom Prism mainJar override)
        let client_jar = if let Some(ref custom_main) = patch_set.custom_main_jar {
            match custom_main {
                ResolvedMainJar::Local(p) => p.clone(),
                ResolvedMainJar::Remote {
                    url,
                    rel_path,
                    sha1,
                    size,
                } => {
                    let dest =
                        LauncherPaths::safe_join_relative(&self.paths.libraries_dir(), rel_path)?;
                    progress.on_progress(ProgressEvent {
                        stage: ProgressStage::DownloadingClient,
                        message: format!("Downloading custom client JAR ({})...", base_version_id),
                        current: 0,
                        total: 1,
                    });
                    let req = DownloadRequest::new(url, &dest)
                        .with_sha1(sha1.clone())
                        .with_size(*size);
                    let cb = make_byte_progress_cb(
                        Arc::clone(&progress),
                        ProgressStage::DownloadingClient,
                        format!("Downloading client JAR ({base_version_id})"),
                    );
                    self.client.download_file_with_progress(&req, cb).await?;
                    dest
                }
            }
        } else {
            let client_artifact = base_metadata
                .downloads
                .as_ref()
                .and_then(|d| d.client.as_ref())
                .ok_or_else(|| {
                    MinecraftError::InvalidMetadata(format!(
                        "Version '{}' is missing client download metadata",
                        base_version_id
                    ))
                })?;
            let jar_path = self.paths.client_jar(&base_version_id);
            progress.on_progress(ProgressEvent {
                stage: ProgressStage::DownloadingClient,
                message: format!("Downloading client JAR ({})...", base_version_id),
                current: 0,
                total: 1,
            });
            let client_req = DownloadRequest::new(&client_artifact.url, &jar_path)
                .with_sha1(client_artifact.sha1.clone())
                .with_size(client_artifact.size);
            let client_cb = make_byte_progress_cb(
                Arc::clone(&progress),
                ProgressStage::DownloadingClient,
                format!("Downloading client JAR ({base_version_id})"),
            );
            self.client
                .download_file_with_progress(&client_req, client_cb)
                .await?;
            jar_path
        };

        // 3. Resolve Java runtime BEFORE Forge/NeoForge installer (so modern installers can run
        //    with the right Java, and legacy 1.12.2 Forge gets Java 8 automatically!)
        let metadata_java_major = base_metadata.java_version.as_ref().map(|j| j.major_version);
        let mut required_java =
            patch_set
                .preferred_java_major()
                .unwrap_or(JavaMajorPolicy::required_for_minecraft(
                    &base_version_id,
                    metadata_java_major,
                )?);
        let loader_name = instance.mod_loader.name.to_ascii_lowercase();
        if matches!(
            loader_name.as_str(),
            "fabric" | "quilt" | "babric" | "ornithe" | "legacyfabric"
        ) {
            let mods_dir = self.paths.minecraft_dir(&instance.instance_id).join("mods");
            if mods_dir.is_dir() {
                let detected =
                    tokio::task::spawn_blocking(move || detect_mods_required_java(&mods_dir))
                        .await
                        .unwrap_or(8);
                required_java = required_java.max(detected);
            }
        }
        let allow_higher = patch_set.compatible_java_majors.is_empty()
            && matches!(
                loader_name.as_str(),
                "vanilla" | "fabric" | "quilt" | "babric" | "ornithe" | "legacyfabric"
            );

        progress.on_progress(ProgressEvent {
            stage: ProgressStage::SelectingJava,
            message: format!("Selecting Java runtime (requires Java {required_java}+)..."),
            current: 0,
            total: 1,
        });
        let pref_java = settings.java_path.clone();
        let runtimes_root_owned = self.paths.runtimes_root.clone();
        let java_res = tokio::task::spawn_blocking(move || {
            JavaResolver::resolve(
                required_java,
                pref_java.as_deref(),
                Some(&runtimes_root_owned),
                allow_higher,
            )
        })
        .await
        .map_err(|e| MinecraftError::InvalidMetadata(format!("Java resolution task error: {e}")))?;
        let java = match java_res {
            Ok(found) => found,
            Err(_) if settings.java_path.is_none() => {
                let managed_major = JavaMajorPolicy::resolve(required_java)?;
                progress.on_progress(ProgressEvent {
                    stage: ProgressStage::InstallingJava,
                    message: format!("Downloading managed Eclipse Temurin Java {managed_major}..."),
                    current: 0,
                    total: 1,
                });
                let java_cb = make_byte_progress_cb(
                    Arc::clone(&progress),
                    ProgressStage::InstallingJava,
                    format!("Downloading managed Java {managed_major}"),
                );
                JavaProvisioner::ensure_managed_with_progress(
                    &self.paths.runtimes_root,
                    required_java,
                    self.client,
                    java_cb,
                )
                .await?
            }
            Err(err) => return Err(err.into()),
        };

        // 4. Merge Mod Loader profile (Fabric, Quilt, Forge, or NeoForge)
        // Defensively clean redundant prefixes (`forge-`, `loader-`, `<mc_version>-`) matching Python's ModLoaderManager.
        let clean_loader_ver = sanitize_loader_version(
            &instance.mod_loader.name,
            &instance.mod_loader.version,
            &base_version_id,
        );
        let metadata = if let Some(kind) = LoaderKind::parse(&instance.mod_loader.name) {
            progress.on_progress(ProgressEvent {
                stage: ProgressStage::InstallingModLoader,
                message: format!(
                    "Resolving {} loader for {}...",
                    kind.as_str(),
                    base_version_id
                ),
                current: 0,
                total: 1,
            });
            let loader_svc = ModLoaderService::new(self.paths, self.client);
            loader_svc
                .install_and_merge(kind, &base_metadata, &clean_loader_ver)
                .await?
        } else if let Some(family) = ForgeFamily::parse(&instance.mod_loader.name) {
            progress.on_progress(ProgressEvent {
                stage: ProgressStage::InstallingModLoader,
                message: format!(
                    "Installing {} {} for {}...",
                    family.as_str(),
                    clean_loader_ver,
                    base_version_id
                ),
                current: 0,
                total: 1,
            });
            let forge_svc = ForgeLoaderService::new(self.paths, self.client);
            let forge_cb = make_byte_progress_cb(
                Arc::clone(&progress),
                ProgressStage::InstallingModLoader,
                format!(
                    "Downloading {} {} installer",
                    family.as_str(),
                    clean_loader_ver
                ),
            );
            forge_svc
                .install_and_merge_with_progress(
                    family,
                    &base_metadata,
                    &clean_loader_ver,
                    Some(&java.path),
                    forge_cb,
                )
                .await?
        } else {
            OptiFineManager::apply_to_version(self.paths, instance, base_metadata)?
        };

        let game_dir = self.paths.minecraft_dir(&instance.instance_id);
        std::fs::create_dir_all(&game_dir)?;

        // If managed Forge OptiFine mod exists, verify its integrity before launching
        if loader_name == "forge" {
            OptiFineManager::verify_forge_mod(self.paths, instance)?;
            if is_legacy_libloader_mc_version(&base_version_id) {
                let libloader_notes =
                    LegacyLibLoaderManager::ensure(&game_dir, &loader_name, self.client).await?;
                for note in libloader_notes {
                    progress.on_progress(ProgressEvent {
                        stage: ProgressStage::DownloadingLibraries,
                        message: note,
                        current: 1,
                        total: 1,
                    });
                }
            }
        }

        // 5. Download libraries/extract natives & download assets concurrently
        let lib_mgr = LibraryManager::new(self.paths, self.client);
        let asset_mgr = AssetManager::new(self.paths, self.client);
        let ((), prepared_assets) = tokio::try_join!(
            lib_mgr.ensure_libraries_with_local_dirs(
                &metadata,
                &patch_set.local_library_dirs,
                Arc::clone(&progress),
            ),
            asset_mgr.ensure_assets_for_instance(&metadata, Some(&game_dir), Arc::clone(&progress)),
        )?;
        let asset_index_id = prepared_assets.index_id;
        let game_assets_dir = prepared_assets.game_assets_dir;

        // 5b. Merge ordered JarMods (if any) into cached instance-local client JAR
        let final_client_jar = if !patch_set.jar_mod_paths.is_empty() {
            let base_jar_owned = client_jar.clone();
            let jarmods_owned = patch_set.jar_mod_paths.clone();
            let cache_dir = instance_dir.join(".mcw");
            tokio::task::spawn_blocking(move || {
                merge_jarmods(&base_jar_owned, &jarmods_owned, &cache_dir)
            })
            .await
            .map_err(|e| {
                MinecraftError::InvalidMetadata(format!("JarMod merge task error: {e}"))
            })??
        } else {
            client_jar
        };

        // 6. Build classpath & launch arguments
        let libraries_dir = self.paths.libraries_dir();
        let natives_dir = self.paths.natives_dir(&metadata.id);
        std::fs::create_dir_all(&natives_dir)?;

        let classpath = ClasspathBuilder::build_with_extra_dirs(
            &metadata,
            &final_client_jar,
            &libraries_dir,
            &patch_set.local_library_dirs,
        );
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
            game_assets_dir.to_string_lossy().to_string(),
        );
        ctx_values.insert("assets_index_name".to_string(), asset_index_id);
        ctx_values.insert("auth_uuid".to_string(), auth.uuid.clone());
        ctx_values.insert("auth_access_token".to_string(), auth.access_token.clone());
        let auth_session = if auth.access_token.trim().is_empty() || auth.access_token == "0" {
            "0".to_string()
        } else {
            format!("token:{}:{}", auth.access_token, auth.uuid.replace('-', ""))
        };
        ctx_values.insert("auth_session".to_string(), auth_session);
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
        ctx_values.insert(
            "natives_directory".to_string(),
            natives_dir.to_string_lossy().to_string(),
        );
        ctx_values.insert("launcher_name".to_string(), LAUNCHER_NAME.to_string());
        ctx_values.insert("launcher_version".to_string(), APP_VERSION.to_string());
        ctx_values.insert("classpath".to_string(), classpath);
        ctx_values.insert(
            "library_directory".to_string(),
            libraries_dir.to_string_lossy().to_string(),
        );
        ctx_values.insert(
            "classpath_separator".to_string(),
            if cfg!(windows) { ";" } else { ":" }.to_string(),
        );

        let (mut jvm_args, game_args) = ArgumentBuilder::build(
            &metadata,
            &ArgumentContext::new(ctx_values.clone()),
            settings,
            auth,
            account_source,
        );
        if metadata.arguments.is_none() && !patch_set.extra_jvm_args.is_empty() {
            for arg in &patch_set.extra_jvm_args {
                jvm_args.push(ArgumentBuilder::substitute(arg, &ctx_values));
            }
        }

        let mut launch_env = vec![
            ("INST_NAME".to_string(), instance.name.clone()),
            ("INST_ID".to_string(), instance.instance_id.clone()),
            (
                "INST_DIR".to_string(),
                self.paths
                    .instance_dir(&instance.instance_id)
                    .to_string_lossy()
                    .into_owned(),
            ),
            (
                "INST_MC_DIR".to_string(),
                game_dir.to_string_lossy().into_owned(),
            ),
            (
                "INST_JAVA".to_string(),
                java.path.to_string_lossy().into_owned(),
            ),
        ];
        for (k, v) in &settings.env_vars {
            let trimmed = k.trim();
            if !trimmed.is_empty() {
                launch_env.push((trimmed.to_string(), v.clone()));
            }
        }

        progress.on_progress(ProgressEvent {
            stage: ProgressStage::Completed,
            message: "Ready to launch".to_string(),
            current: 1,
            total: 1,
        });

        Ok(PreparedLaunch {
            version_id: metadata.id.clone(),
            java: java.clone(),
            metadata: metadata.clone(),
            spec: LaunchSpec {
                java_executable: java.path,
                working_dir: game_dir,
                jvm_args,
                main_class: metadata.main_class,
                game_args,
                wrapper_command: (!settings.wrapper_command.trim().is_empty())
                    .then(|| settings.wrapper_command.trim().to_string()),
                env_vars: launch_env,
                enable_gamemode: settings.enable_gamemode,
                enable_mangohud: settings.enable_mangohud,
            },
        })
    }
}

fn make_byte_progress_cb(
    progress: Arc<dyn ProgressSink>,
    stage: ProgressStage,
    label: String,
) -> impl Fn(u64, u64) + Send + Sync + 'static {
    use std::sync::atomic::{AtomicU64, Ordering};
    let last_reported = Arc::new(AtomicU64::new(0));
    move |done, total| {
        if done == 0 && total == 0 {
            return;
        }
        let prev = last_reported.load(Ordering::Relaxed);
        let finished = total > 0 && done >= total;
        if finished || prev == 0 || done.saturating_sub(prev) >= 128 * 1024 {
            last_reported.store(done.max(1), Ordering::Relaxed);
            let msg = if total > 0 {
                format!(
                    "{label} ({:.1} / {:.1} MB)...",
                    done as f64 / (1024.0 * 1024.0),
                    total as f64 / (1024.0 * 1024.0)
                )
            } else {
                format!("{label} ({:.1} MB)...", done as f64 / (1024.0 * 1024.0))
            };
            progress.on_progress(ProgressEvent {
                stage,
                message: msg,
                current: done,
                total: total.max(done),
            });
        }
    }
}

fn sanitize_loader_version(loader_name: &str, raw_version: &str, game_version: &str) -> String {
    let canonical = loader_name.trim().to_ascii_lowercase();
    let mut ver = raw_version.trim().to_string();
    for prefix in [
        format!("{canonical}-"),
        format!("{canonical}/"),
        format!("{canonical}_"),
    ] {
        if !canonical.is_empty()
            && ver.len() > prefix.len()
            && ver[..prefix.len()].eq_ignore_ascii_case(&prefix)
        {
            ver = ver[prefix.len()..].trim().to_string();
        }
    }
    if matches!(
        canonical.as_str(),
        "fabric" | "quilt" | "babric" | "ornithe" | "legacyfabric"
    ) && ver.len() > 7
        && ver[..7].eq_ignore_ascii_case("loader-")
    {
        ver = ver[7..].trim().to_string();
    }
    let gv = game_version.trim();
    if !gv.is_empty() {
        let gv_prefix = format!("{gv}-");
        if ver.len() > gv_prefix.len() && ver[..gv_prefix.len()].eq_ignore_ascii_case(&gv_prefix) {
            ver = ver[gv_prefix.len()..].trim().to_string();
        }
    }
    let lower = ver.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "" | "-1" | "auto" | "latest" | "recommended" | "none"
    ) {
        String::new()
    } else {
        ver
    }
}

fn is_legacy_libloader_mc_version(game_version: &str) -> bool {
    let trimmed = game_version.trim();
    let Some(rest) = trimmed.strip_prefix("1.") else {
        return false;
    };
    let minor_str = rest.split(['.', '-', ' ']).next().unwrap_or("");
    minor_str.parse::<u32>().is_ok_and(|minor| minor <= 12)
}

#[cfg(test)]
mod tests {
    use super::is_legacy_libloader_mc_version;

    #[test]
    fn gates_legacy_libloader_strictly_to_pre_1_13_forge_versions() {
        assert!(is_legacy_libloader_mc_version("1.7.10"));
        assert!(is_legacy_libloader_mc_version("1.8.9"));
        assert!(is_legacy_libloader_mc_version("1.12.2"));
        assert!(!is_legacy_libloader_mc_version("1.13"));
        assert!(!is_legacy_libloader_mc_version("1.20.1"));
        assert!(!is_legacy_libloader_mc_version("1.21.4"));
        assert!(!is_legacy_libloader_mc_version("26.3"));
    }
}
