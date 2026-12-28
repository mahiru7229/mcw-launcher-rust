use crate::{MinecraftError, Result};
use mcw_models::minecraft::{
    ArgumentEntry, Arguments, DownloadArtifact, LibraryDownloads, LibraryEntry, Rule,
    VersionMetadata,
};
use mcw_net::DownloadClient;
use mcw_storage::{atomic_write_text, LauncherPaths};
use serde::Deserialize;
use std::collections::HashMap;
use std::fs;

const FABRIC_META_BASE: &str = "https://meta.fabricmc.net/v2";
const QUILT_META_BASE: &str = "https://meta.quiltmc.org/v3";
const BABRIC_META_BASE: &str = "https://meta.babric.glass-launcher.net/v2";
const ORNITHE_META_BASE: &str = "https://meta.ornithemc.net/v3";
const LEGACY_FABRIC_META_BASE: &str = "https://meta.legacyfabric.net/v2";

const FABRIC_MAVEN_DEFAULT: &str = "https://maven.fabricmc.net/";
const QUILT_MAVEN_DEFAULT: &str = "https://maven.quiltmc.org/repository/release/";
const BABRIC_MAVEN_DEFAULT: &str = "https://maven.glass-launcher.net/babric/";
const ORNITHE_MAVEN_DEFAULT: &str = "https://maven.ornithemc.net/releases/";
const LEGACY_FABRIC_MAVEN_DEFAULT: &str = "https://repo.legacyfabric.net/repository/legacyfabric/";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoaderKind {
    Fabric,
    Quilt,
    Babric,
    Ornithe,
    LegacyFabric,
}

impl LoaderKind {
    pub fn parse(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "fabric" => Some(Self::Fabric),
            "quilt" => Some(Self::Quilt),
            "babric" => Some(Self::Babric),
            "ornithe" | "ornithemc" => Some(Self::Ornithe),
            "legacyfabric" | "legacy-fabric" | "legacy_fabric" => Some(Self::LegacyFabric),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Fabric => "fabric",
            Self::Quilt => "quilt",
            Self::Babric => "babric",
            Self::Ornithe => "ornithe",
            Self::LegacyFabric => "legacyfabric",
        }
    }

    pub fn meta_base(&self) -> &'static str {
        match self {
            Self::Fabric => FABRIC_META_BASE,
            Self::Quilt => QUILT_META_BASE,
            Self::Babric => BABRIC_META_BASE,
            Self::Ornithe => ORNITHE_META_BASE,
            Self::LegacyFabric => LEGACY_FABRIC_META_BASE,
        }
    }

    pub fn loader_segment(&self) -> &'static str {
        match self {
            Self::Ornithe => "fabric-loader",
            _ => "loader",
        }
    }

    fn default_maven(&self) -> &'static str {
        match self {
            Self::Fabric => FABRIC_MAVEN_DEFAULT,
            Self::Quilt => QUILT_MAVEN_DEFAULT,
            Self::Babric => BABRIC_MAVEN_DEFAULT,
            Self::Ornithe => ORNITHE_MAVEN_DEFAULT,
            Self::LegacyFabric => LEGACY_FABRIC_MAVEN_DEFAULT,
        }
    }
}

#[derive(Debug, Clone)]
pub struct LoaderVersionEntry {
    pub version: String,
    pub stable: bool,
}

#[derive(Debug, Deserialize)]
struct LoaderProfileJson {
    id: String,
    #[serde(rename = "mainClass")]
    main_class: String,
    #[serde(default)]
    arguments: Option<Arguments>,
    #[serde(default)]
    libraries: Vec<MavenProfileLibrary>,
}

#[derive(Debug, Deserialize)]
struct MavenProfileLibrary {
    name: String,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    sha1: Option<String>,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    downloads: Option<LibraryDownloads>,
    #[serde(default)]
    natives: Option<HashMap<String, String>>,
    #[serde(default)]
    rules: Vec<Rule>,
}

pub struct ModLoaderService<'a> {
    paths: &'a LauncherPaths,
    client: &'a DownloadClient,
}

impl<'a> ModLoaderService<'a> {
    pub fn new(paths: &'a LauncherPaths, client: &'a DownloadClient) -> Self {
        Self { paths, client }
    }

    pub async fn list_versions(
        &self,
        kind: LoaderKind,
        game_version: &str,
    ) -> Result<Vec<LoaderVersionEntry>> {
        let url = format!(
            "{}/versions/{}/{game_version}",
            kind.meta_base(),
            kind.loader_segment()
        );
        let raw = self.client.get_text(&url).await?;
        let arr: Vec<serde_json::Value> = serde_json::from_str(&raw)?;

        let mut out = Vec::new();
        for item in arr {
            let loader = item.get("loader").unwrap_or(&item);
            let Some(version) = loader.get("version").and_then(|v| v.as_str()) else {
                continue;
            };
            let version = version.trim();
            if version.is_empty() {
                continue;
            }
            let stable = loader
                .get("stable")
                .and_then(|v| v.as_bool())
                .unwrap_or_else(|| !version.contains('-'));
            out.push(LoaderVersionEntry {
                version: version.to_string(),
                stable,
            });
        }
        Ok(out)
    }

    pub async fn resolve_version(
        &self,
        kind: LoaderKind,
        game_version: &str,
        requested: &str,
    ) -> Result<String> {
        let trimmed = requested.trim();
        if !trimmed.is_empty() && trimmed != "-1" && !trimmed.eq_ignore_ascii_case("latest") {
            return Ok(trimmed.to_string());
        }
        let versions = self.list_versions(kind, game_version).await?;
        versions
            .iter()
            .find(|v| v.stable)
            .or_else(|| versions.first())
            .map(|v| v.version.clone())
            .ok_or_else(|| {
                MinecraftError::InvalidMetadata(format!(
                    "No {} loader versions available for Minecraft {game_version}",
                    kind.as_str()
                ))
            })
    }

    pub async fn install_and_merge(
        &self,
        kind: LoaderKind,
        base: &VersionMetadata,
        loader_version: &str,
    ) -> Result<VersionMetadata> {
        let resolved_loader = self.resolve_version(kind, &base.id, loader_version).await?;
        let cache_id = format!("{}-{}-{}", kind.as_str(), resolved_loader, base.id);
        let cache_path = self.paths.version_json(&cache_id);

        if cache_path.is_file() {
            if let Ok(raw) = fs::read_to_string(&cache_path) {
                if let Ok(profile) = serde_json::from_str::<LoaderProfileJson>(&raw) {
                    return Ok(merge_loader_profile(base, &profile, kind.default_maven()));
                }
            }
        }

        let url = format!(
            "{}/versions/{}/{}/{}/profile/json",
            kind.meta_base(),
            kind.loader_segment(),
            base.id,
            resolved_loader
        );

        let raw = self.client.get_text(&url).await?;
        let _ = atomic_write_text(&cache_path, &raw);

        let profile: LoaderProfileJson = serde_json::from_str(&raw)?;
        Ok(merge_loader_profile(base, &profile, kind.default_maven()))
    }
}

fn merge_loader_profile(
    base: &VersionMetadata,
    profile: &LoaderProfileJson,
    default_maven: &str,
) -> VersionMetadata {
    let mut merged = base.clone();
    merged.id = profile.id.clone();
    merged.inherits_from = Some(base.id.clone());
    merged.main_class = profile.main_class.clone();

    // Append loader Maven libraries so ClasspathBuilder deduplication prefers them over base.
    for lib in &profile.libraries {
        if let Some(entry) = maven_library_to_entry(lib, default_maven) {
            merged.libraries.push(entry);
        }
    }

    if let Some(ref loader_args) = profile.arguments {
        match merged.arguments {
            Some(ref mut base_args) => {
                base_args.jvm.extend(loader_args.jvm.iter().cloned());
                base_args.game.extend(loader_args.game.iter().cloned());
            }
            None => {
                let mut jvm = Vec::new();
                let has_classpath = loader_args.jvm.iter().any(|entry| match entry {
                    ArgumentEntry::Simple(s) => s.contains("${classpath}"),
                    ArgumentEntry::Conditional { value, .. } => {
                        value.as_vec().iter().any(|s| s.contains("${classpath}"))
                    }
                });
                if !has_classpath {
                    for arg in [
                        "-Djava.library.path=${natives_directory}",
                        "-Dminecraft.launcher.brand=${launcher_name}",
                        "-Dminecraft.launcher.version=${launcher_version}",
                        "-cp",
                        "${classpath}",
                    ] {
                        jvm.push(ArgumentEntry::Simple(arg.to_string()));
                    }
                }
                jvm.extend(loader_args.jvm.iter().cloned());

                let mut game = loader_args.game.clone();
                if game.is_empty() {
                    if let Some(ref legacy) = base.minecraft_arguments {
                        game.extend(
                            legacy
                                .split_whitespace()
                                .map(|tok| ArgumentEntry::Simple(tok.to_string())),
                        );
                    }
                }
                merged.arguments = Some(Arguments { game, jvm });
            }
        }
    }

    merged
}

fn maven_library_to_entry(lib: &MavenProfileLibrary, default_maven: &str) -> Option<LibraryEntry> {
    if let Some(mut downloads) = lib.downloads.clone() {
        if let Some(ref mut artifact) = downloads.artifact {
            let need_path = artifact
                .path
                .as_deref()
                .map(str::trim)
                .is_none_or(str::is_empty);
            if need_path {
                artifact.path = maven_coordinate_to_path(&lib.name);
            }
            if artifact.url.trim().is_empty() {
                if let Some(ref rel_path) = artifact.path {
                    let base_url = lib
                        .url
                        .as_deref()
                        .filter(|u| !u.trim().is_empty())
                        .unwrap_or(default_maven);
                    artifact.url = format!("{}/{}", base_url.trim_end_matches('/'), rel_path);
                }
            }
            if artifact.sha1.is_none() {
                artifact.sha1 = lib.sha1.clone();
            }
            if artifact.size == 0 {
                artifact.size = lib.size;
            }
        }
        return Some(LibraryEntry {
            name: lib.name.clone(),
            url: lib.url.clone(),
            downloads: Some(downloads),
            rules: lib.rules.clone(),
            natives: lib.natives.clone(),
            clientreq: None,
        });
    }

    let rel_path = maven_coordinate_to_path(&lib.name)?;
    let base_url = lib
        .url
        .as_deref()
        .filter(|u| !u.trim().is_empty())
        .unwrap_or(default_maven);
    let url = format!("{}/{}", base_url.trim_end_matches('/'), rel_path);

    Some(LibraryEntry {
        name: lib.name.clone(),
        url: lib.url.clone(),
        downloads: Some(LibraryDownloads {
            artifact: Some(DownloadArtifact {
                path: Some(rel_path),
                sha1: lib.sha1.clone(),
                size: lib.size,
                url,
            }),
            classifiers: HashMap::new(),
        }),
        rules: lib.rules.clone(),
        natives: lib.natives.clone(),
        clientreq: None,
    })
}

pub fn maven_coordinate_to_path(coordinate: &str) -> Option<String> {
    let raw = coordinate.trim();
    let (coord, ext) = raw
        .rsplit_once('@')
        .map(|(l, r)| (l, if r.trim().is_empty() { "jar" } else { r.trim() }))
        .unwrap_or((raw, "jar"));
    let parts: Vec<&str> = coord.split(':').map(str::trim).collect();
    if parts.len() < 3 {
        return None;
    }
    let (group, artifact, version) = (parts[0], parts[1], parts[2]);
    let classifier = parts.get(3).copied().unwrap_or("");
    if group.is_empty() || artifact.is_empty() || version.is_empty() {
        return None;
    }
    let group_path = group.replace('.', "/");
    let filename = if classifier.is_empty() {
        format!("{artifact}-{version}.{ext}")
    } else {
        format!("{artifact}-{version}-{classifier}.{ext}")
    };
    Some(format!("{group_path}/{artifact}/{version}/{filename}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_maven_coordinates_to_paths() {
        assert_eq!(
            maven_coordinate_to_path("net.fabricmc:fabric-loader:0.16.10"),
            Some("net/fabricmc/fabric-loader/0.16.10/fabric-loader-0.16.10.jar".to_string())
        );
        assert_eq!(
            maven_coordinate_to_path("org.ow2.asm:asm:9.7.1:sources@jar"),
            Some("org/ow2/asm/asm/9.7.1/asm-9.7.1-sources.jar".to_string())
        );
    }

    #[test]
    fn merges_fabric_profile_onto_vanilla_metadata() {
        let base = VersionMetadata {
            id: "1.21.4".to_string(),
            version_type: "release".to_string(),
            main_class: "net.minecraft.client.main.Main".to_string(),
            inherits_from: None,
            asset_index: None,
            assets: Some("19".to_string()),
            downloads: None,
            libraries: vec![],
            java_version: None,
            arguments: None,
            minecraft_arguments: None,
        };
        let profile = LoaderProfileJson {
            id: "fabric-loader-0.16.10-1.21.4".to_string(),
            main_class: "net.fabricmc.loader.impl.launch.knot.KnotClient".to_string(),
            arguments: None,
            libraries: vec![MavenProfileLibrary {
                name: "net.fabricmc:fabric-loader:0.16.10".to_string(),
                url: Some("https://maven.fabricmc.net/".to_string()),
                sha1: None,
                size: 0,
                downloads: None,
                natives: None,
                rules: Vec::new(),
            }],
        };

        let merged = merge_loader_profile(&base, &profile, FABRIC_MAVEN_DEFAULT);
        assert_eq!(merged.inherits_from.as_deref(), Some("1.21.4"));
        assert_eq!(
            merged.main_class,
            "net.fabricmc.loader.impl.launch.knot.KnotClient"
        );
        assert_eq!(merged.libraries.len(), 1);
        let art = merged.libraries[0]
            .downloads
            .as_ref()
            .unwrap()
            .artifact
            .as_ref()
            .unwrap();
        assert_eq!(
            art.url,
            "https://maven.fabricmc.net/net/fabricmc/fabric-loader/0.16.10/fabric-loader-0.16.10.jar"
        );
    }

    #[tokio::test]
    async fn fabric_install_and_merge_uses_cached_profile_without_network() {
        let dir = tempfile::tempdir().unwrap();
        let paths = LauncherPaths::portable(dir.path());
        paths.initialize().unwrap();

        let base = VersionMetadata {
            id: "1.21.4".to_string(),
            version_type: "release".to_string(),
            main_class: "net.minecraft.client.main.Main".to_string(),
            inherits_from: None,
            asset_index: None,
            assets: Some("19".to_string()),
            downloads: None,
            libraries: vec![],
            java_version: None,
            arguments: None,
            minecraft_arguments: None,
        };

        let cache_path = paths.version_json("fabric-0.16.10-1.21.4");
        fs::create_dir_all(cache_path.parent().unwrap()).unwrap();
        fs::write(
            &cache_path,
            r#"{
                "id": "fabric-loader-0.16.10-1.21.4",
                "mainClass": "net.fabricmc.loader.impl.launch.knot.KnotClient",
                "libraries": [
                    {
                        "name": "net.fabricmc:fabric-loader:0.16.10",
                        "url": "https://maven.fabricmc.net/"
                    }
                ]
            }"#,
        )
        .unwrap();

        let client = DownloadClient::new().unwrap();
        let svc = ModLoaderService::new(&paths, &client);
        let merged = svc
            .install_and_merge(LoaderKind::Fabric, &base, "0.16.10")
            .await
            .expect("pinned cached Fabric profile must load offline without network");
        assert_eq!(merged.id, "fabric-loader-0.16.10-1.21.4");
        assert_eq!(
            merged.main_class,
            "net.fabricmc.loader.impl.launch.knot.KnotClient"
        );
        assert_eq!(merged.libraries.len(), 1);
    }

    #[test]
    fn parses_all_fabric_family_loaders_and_meta_endpoints() {
        assert_eq!(LoaderKind::parse("babric"), Some(LoaderKind::Babric));
        assert_eq!(LoaderKind::parse("ornithe"), Some(LoaderKind::Ornithe));
        assert_eq!(LoaderKind::parse("ornithemc"), Some(LoaderKind::Ornithe));
        assert_eq!(
            LoaderKind::parse("legacy-fabric"),
            Some(LoaderKind::LegacyFabric)
        );
        assert_eq!(
            LoaderKind::parse("legacyfabric"),
            Some(LoaderKind::LegacyFabric)
        );
        assert_eq!(
            LoaderKind::Babric.meta_base(),
            "https://meta.babric.glass-launcher.net/v2"
        );
        assert_eq!(
            LoaderKind::Ornithe.meta_base(),
            "https://meta.ornithemc.net/v3"
        );
        assert_eq!(LoaderKind::Ornithe.loader_segment(), "fabric-loader");
        assert_eq!(
            LoaderKind::LegacyFabric.meta_base(),
            "https://meta.legacyfabric.net/v2"
        );
        assert_eq!(LoaderKind::LegacyFabric.loader_segment(), "loader");
    }

    #[test]
    fn merges_babric_profile_preserving_lwjgl_natives_and_classifiers() {
        let base = VersionMetadata {
            id: "b1.7.3".to_string(),
            version_type: "old_beta".to_string(),
            main_class: "net.minecraft.launchwrapper.Launch".to_string(),
            inherits_from: None,
            asset_index: None,
            assets: Some("pre-1.6".to_string()),
            downloads: None,
            libraries: vec![],
            java_version: None,
            arguments: None,
            minecraft_arguments: Some(
                "${auth_player_name} ${auth_session} --gameDir ${game_directory} --assetsDir ${game_assets}"
                    .to_string(),
            ),
        };
        let profile: LoaderProfileJson = serde_json::from_str(
            r#"{
                "id": "fabric-loader-0.20.1-b1.7.3",
                "mainClass": "net.fabricmc.loader.impl.launch.knot.KnotClient",
                "arguments": {
                    "game": ["${auth_player_name}", "${auth_session}", "--gameDir", "${game_directory}", "--assetsDir", "${game_assets}"],
                    "jvm": ["-DFabricMcEmu= net.minecraft.client.main.Main ", "-cp", "${classpath}", "-Djava.library.path=${natives_directory}"]
                },
                "libraries": [
                    {
                        "name": "babric:intermediary-upstream:b1.7.3",
                        "url": "https://maven.glass-launcher.net/babric/"
                    },
                    {
                        "name": "org.lwjgl.lwjgl:lwjgl-platform:2.9.4-babric.1",
                        "url": "https://maven.glass-launcher.net/babric/",
                        "natives": { "windows": "natives-windows", "linux": "natives-linux" },
                        "downloads": {
                            "classifiers": {
                                "natives-windows": {
                                    "path": "org/lwjgl/lwjgl/lwjgl-platform/2.9.4-babric.1/lwjgl-platform-2.9.4-babric.1-natives-windows.jar",
                                    "url": "https://maven.glass-launcher.net/babric/org/lwjgl/lwjgl/lwjgl-platform/2.9.4-babric.1/lwjgl-platform-2.9.4-babric.1-natives-windows.jar",
                                    "size": 674816,
                                    "sha1": "e4f0bfdb3d0c436c53cac5ac1fdf61ac5e7d8f45"
                                }
                            }
                        }
                    }
                ]
            }"#,
        )
        .unwrap();

        let merged = merge_loader_profile(&base, &profile, LoaderKind::Babric.default_maven());
        assert_eq!(merged.libraries.len(), 2);
        let lwjgl = &merged.libraries[1];
        assert!(lwjgl
            .natives
            .as_ref()
            .is_some_and(|n| n.get("windows").map(String::as_str) == Some("natives-windows")));
        assert!(lwjgl
            .downloads
            .as_ref()
            .is_some_and(|d| d.classifiers.contains_key("natives-windows")));
        let args = merged.arguments.as_ref().unwrap();
        assert_eq!(args.game.len(), 6);
        assert!(args.jvm.iter().any(|e| match e {
            ArgumentEntry::Simple(s) => s == "${classpath}",
            _ => false,
        }));
    }

    #[test]
    fn merges_ornithe_hybrid_arguments_with_legacy_classpath_and_game_args() {
        let base = VersionMetadata {
            id: "b1.7.3".to_string(),
            version_type: "old_beta".to_string(),
            main_class: "net.minecraft.launchwrapper.Launch".to_string(),
            inherits_from: None,
            asset_index: None,
            assets: Some("pre-1.6".to_string()),
            downloads: None,
            libraries: vec![],
            java_version: None,
            arguments: None,
            minecraft_arguments: Some(
                "${auth_player_name} ${auth_session} --gameDir ${game_directory} --assetsDir ${game_assets}"
                    .to_string(),
            ),
        };
        let profile: LoaderProfileJson = serde_json::from_str(
            r#"{
                "id": "fabric-loader-0.20.1-b1.7.3-ornithe-gen2",
                "mainClass": "net.fabricmc.loader.impl.launch.knot.KnotClient",
                "arguments": {
                    "jvm": ["-Dfabric.fixPackageAccess=true", "-Dfabric.gameVersion=b1.7.3"],
                    "game": []
                },
                "libraries": [
                    {
                        "name": "net.ornithemc:calamus-intermediary-gen2:b1.7.3",
                        "url": "https://maven.ornithemc.net/releases/"
                    }
                ]
            }"#,
        )
        .unwrap();

        let merged = merge_loader_profile(&base, &profile, LoaderKind::Ornithe.default_maven());
        let args = merged.arguments.as_ref().unwrap();
        let jvm_strs: Vec<&str> = args
            .jvm
            .iter()
            .filter_map(|e| match e {
                ArgumentEntry::Simple(s) => Some(s.as_str()),
                _ => None,
            })
            .collect();
        assert!(jvm_strs.contains(&"-cp"));
        assert!(jvm_strs.contains(&"${classpath}"));
        assert!(jvm_strs.contains(&"-Djava.library.path=${natives_directory}"));
        assert!(jvm_strs.contains(&"-Dfabric.fixPackageAccess=true"));
        assert_eq!(args.game.len(), 6);
    }
}
