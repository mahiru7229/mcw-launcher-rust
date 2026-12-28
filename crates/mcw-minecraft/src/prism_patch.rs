use crate::modloader::maven_coordinate_to_path;
use crate::{MinecraftError, Result};
use mcw_models::minecraft::{
    ArgumentEntry, AssetIndexInfo, DownloadArtifact, LibraryDownloads, LibraryEntry, Rule,
    VersionMetadata,
};
use mcw_storage::{atomic_write_json, LauncherPaths};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

const LAUNCHWRAPPER_COORD: &str = "net.minecraft:launchwrapper:1.5";
const LAUNCHWRAPPER_URL: &str =
    "https://libraries.minecraft.net/net/minecraft/launchwrapper/1.5/launchwrapper-1.5.jar";
const LAUNCHWRAPPER_MAIN_CLASS: &str = "net.minecraft.launchwrapper.Launch";
const ALPHA_TWEAKER: &str = "net.minecraft.launchwrapper.AlphaVanillaTweaker";

#[derive(Debug, Clone, Deserialize)]
struct MmcPackFile {
    #[serde(default)]
    components: Vec<MmcPackComponent>,
}

#[derive(Debug, Clone, Deserialize)]
struct MmcPackComponent {
    uid: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    disabled: bool,
    #[serde(rename = "cachedName", default)]
    cached_name: String,
}

#[derive(Debug, Clone, Deserialize)]
struct OneSixPatchFile {
    #[serde(default)]
    uid: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    version: String,
    #[serde(rename = "type", default)]
    patch_type: String,
    #[serde(rename = "mainClass", default)]
    main_class: Option<String>,
    #[serde(rename = "appletClass", default)]
    applet_class: Option<String>,
    #[serde(rename = "mainJar", default)]
    main_jar: Option<PrismLibrary>,
    #[serde(rename = "assetIndex", default)]
    asset_index: Option<AssetIndexInfo>,
    #[serde(rename = "minecraftArguments", default)]
    minecraft_arguments: Option<String>,
    #[serde(default)]
    libraries: Vec<PrismLibrary>,
    #[serde(rename = "+libraries", default)]
    plus_libraries: Vec<PrismLibrary>,
    #[serde(rename = "jarMods", default)]
    jar_mods: Vec<PrismLibrary>,
    #[serde(rename = "+jarMods", default)]
    plus_jar_mods: Vec<PrismLibrary>,
    #[serde(rename = "+tweakers", default)]
    plus_tweakers: Vec<String>,
    #[serde(rename = "+jvmArgs", default)]
    plus_jvm_args: Vec<String>,
    #[serde(rename = "+agents", default)]
    plus_agents: Vec<PrismAgent>,
    #[serde(default)]
    traits: Vec<String>,
    #[serde(rename = "+traits", default)]
    plus_traits: Vec<String>,
    #[serde(rename = "compatibleJavaMajors", default)]
    compatible_java_majors: Vec<u32>,
}

#[derive(Debug, Clone, Deserialize)]
struct PrismLibrary {
    #[serde(default)]
    name: String,
    #[serde(default)]
    url: Option<String>,
    #[serde(rename = "MMC-hint", default)]
    mmc_hint: Option<String>,
    #[serde(rename = "MMC-filename", default)]
    mmc_filename: Option<String>,
    #[serde(rename = "MMC-absoluteUrl", default)]
    mmc_absolute_url: Option<String>,
    #[serde(default)]
    downloads: Option<LibraryDownloads>,
    #[serde(default)]
    rules: Vec<Rule>,
    #[serde(default)]
    natives: Option<HashMap<String, String>>,
    #[serde(default)]
    clientreq: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
struct PrismAgent {
    #[serde(default)]
    name: String,
    #[serde(default)]
    url: Option<String>,
    #[serde(rename = "MMC-hint", default)]
    mmc_hint: Option<String>,
    #[serde(rename = "MMC-filename", default)]
    mmc_filename: Option<String>,
    #[serde(rename = "MMC-absoluteUrl", default)]
    mmc_absolute_url: Option<String>,
    #[serde(default)]
    downloads: Option<LibraryDownloads>,
    #[serde(default)]
    argument: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolvedMainJar {
    Local(PathBuf),
    Remote {
        url: String,
        rel_path: String,
        sha1: Option<String>,
        size: u64,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PatchSummary {
    pub uid: String,
    pub name: String,
    pub version: String,
    pub has_patch_file: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JarModEntry {
    pub filename: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Default)]
pub struct PrismPatchSet {
    pub summaries: Vec<PatchSummary>,
    pub has_net_minecraft_patch: bool,
    pub replaces_base_libraries: bool,
    pub base_version: Option<String>,
    pub version_type: Option<String>,
    pub main_class: Option<String>,
    pub applet_class: Option<String>,
    pub custom_main_jar: Option<ResolvedMainJar>,
    pub asset_index: Option<AssetIndexInfo>,
    pub minecraft_arguments: Option<String>,
    pub libraries: Vec<LibraryEntry>,
    pub jar_mod_paths: Vec<PathBuf>,
    pub tweakers: Vec<String>,
    pub traits: Vec<String>,
    pub extra_jvm_args: Vec<String>,
    pub compatible_java_majors: Vec<u32>,
    pub local_library_dirs: Vec<PathBuf>,
}

impl PrismPatchSet {
    pub fn has_patches(&self) -> bool {
        !self.summaries.is_empty()
            || !self.libraries.is_empty()
            || !self.jar_mod_paths.is_empty()
            || self.custom_main_jar.is_some()
            || !self.tweakers.is_empty()
            || !self.extra_jvm_args.is_empty()
    }

    pub fn load(instance_dir: &Path) -> Result<Self> {
        let mut set = Self::default();
        let patches_dir = instance_dir.join("patches");
        let libs_dir = instance_dir.join("libraries");
        if libs_dir.is_dir() {
            set.local_library_dirs.push(libs_dir.clone());
        }

        let mut ordered_patches: Vec<(String, OneSixPatchFile)> = Vec::new();
        let mmc_pack_path = instance_dir.join("mmc-pack.json");
        if mmc_pack_path.is_file() {
            if let Ok(raw) = fs::read_to_string(&mmc_pack_path) {
                if let Ok(pack) = serde_json::from_str::<MmcPackFile>(&raw) {
                    for comp in pack.components {
                        if comp.disabled || comp.uid.trim().is_empty() {
                            continue;
                        }
                        let patch_path = patches_dir.join(format!("{}.json", comp.uid.trim()));
                        let has_file = patch_path.is_file();
                        set.summaries.push(PatchSummary {
                            uid: comp.uid.clone(),
                            name: if comp.cached_name.trim().is_empty() {
                                comp.uid.clone()
                            } else {
                                comp.cached_name.clone()
                            },
                            version: comp.version.clone(),
                            has_patch_file: has_file,
                        });
                        if has_file {
                            let patch_raw = fs::read_to_string(&patch_path)?;
                            let parsed: OneSixPatchFile = serde_json::from_str(&patch_raw)?;
                            ordered_patches.push((comp.uid, parsed));
                        }
                    }
                }
            }
        } else if patches_dir.is_dir() {
            let mut files: Vec<PathBuf> = fs::read_dir(&patches_dir)?
                .filter_map(|e| e.ok().map(|x| x.path()))
                .filter(|p| {
                    p.is_file()
                        && p.extension()
                            .and_then(|e| e.to_str())
                            .is_some_and(|e| e.eq_ignore_ascii_case("json"))
                })
                .collect();
            files.sort();
            for patch_path in files {
                let stem = patch_path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_string();
                let patch_raw = fs::read_to_string(&patch_path)?;
                let parsed: OneSixPatchFile = serde_json::from_str(&patch_raw)?;
                let uid = if parsed.uid.trim().is_empty() {
                    stem
                } else {
                    parsed.uid.clone()
                };
                set.summaries.push(PatchSummary {
                    uid: uid.clone(),
                    name: if parsed.name.trim().is_empty() {
                        uid.clone()
                    } else {
                        parsed.name.clone()
                    },
                    version: parsed.version.clone(),
                    has_patch_file: true,
                });
                ordered_patches.push((uid, parsed));
            }
        }

        let mut declared_jarmods: Vec<String> = Vec::new();
        for (fallback_uid, patch) in ordered_patches {
            let uid = if patch.uid.trim().is_empty() {
                fallback_uid
            } else {
                patch.uid.clone()
            };
            let is_mc = uid == "net.minecraft";
            if is_mc {
                set.has_net_minecraft_patch = true;
                if !patch.libraries.is_empty() {
                    set.replaces_base_libraries = true;
                }
                if !patch.version.trim().is_empty() {
                    set.base_version = Some(patch.version.trim().to_string());
                }
                if !patch.patch_type.trim().is_empty() {
                    set.version_type = Some(patch.patch_type.trim().to_string());
                }
                if patch.asset_index.is_some() {
                    set.asset_index = patch.asset_index.clone();
                }
            }
            for tr in patch.traits.iter().chain(patch.plus_traits.iter()) {
                let t = tr.trim();
                if !t.is_empty() && !set.traits.iter().any(|existing| existing == t) {
                    set.traits.push(t.to_string());
                }
            }
            if let Some(mc) = patch
                .main_class
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                set.main_class = Some(mc.to_string());
            }
            if let Some(ac) = patch
                .applet_class
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                set.applet_class = Some(ac.to_string());
            }
            if let Some(ref main_jar) = patch.main_jar {
                if let Some(resolved) = resolve_main_jar(main_jar, instance_dir) {
                    set.custom_main_jar = Some(resolved);
                }
            }
            if let Some(ref args) = patch.minecraft_arguments {
                if !args.trim().is_empty() {
                    set.minecraft_arguments = Some(args.clone());
                }
            }
            if !patch.compatible_java_majors.is_empty() {
                set.compatible_java_majors = patch.compatible_java_majors.clone();
            }
            for lib in patch.libraries.iter().chain(patch.plus_libraries.iter()) {
                if let Some(entry) = prism_library_to_entry(lib, &libs_dir) {
                    set.libraries.push(entry);
                }
            }
            for jm in patch.jar_mods.iter().chain(patch.plus_jar_mods.iter()) {
                if let Some(fname) = extract_jarmod_filename(jm) {
                    if !declared_jarmods.contains(&fname) {
                        declared_jarmods.push(fname);
                    }
                }
            }
            for tw in patch.plus_tweakers {
                let t = tw.trim();
                if !t.is_empty() {
                    set.tweakers.push(t.to_string());
                }
            }
            for ja in patch.plus_jvm_args {
                let a = ja.trim();
                if !a.is_empty() {
                    set.extra_jvm_args.push(a.to_string());
                }
            }
            for agent in patch.plus_agents {
                let as_lib = PrismLibrary {
                    name: agent.name,
                    url: agent.url,
                    mmc_hint: agent.mmc_hint,
                    mmc_filename: agent.mmc_filename,
                    mmc_absolute_url: agent.mmc_absolute_url,
                    downloads: agent.downloads,
                    rules: Vec::new(),
                    natives: None,
                    clientreq: None,
                };
                if let Some(entry) = prism_library_to_entry(&as_lib, &libs_dir) {
                    let rel = entry
                        .downloads
                        .as_ref()
                        .and_then(|d| d.artifact.as_ref())
                        .and_then(|a| a.path.as_deref())
                        .unwrap_or("");
                    if !rel.is_empty() {
                        let local_candidate = libs_dir.join(rel);
                        let arg_suffix = agent
                            .argument
                            .as_deref()
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .map(|s| format!("={s}"))
                            .unwrap_or_default();
                        if local_candidate.is_file() {
                            set.extra_jvm_args.push(format!(
                                "-javaagent:{}{}",
                                local_candidate.display(),
                                arg_suffix
                            ));
                        } else {
                            set.extra_jvm_args.push(format!(
                                "-javaagent:${{library_directory}}/{rel}{arg_suffix}"
                            ));
                        }
                    }
                    set.libraries.push(entry);
                }
            }
        }

        if cfg!(target_os = "macos")
            && set
                .traits
                .iter()
                .any(|t| t.eq_ignore_ascii_case("FirstThreadOnMacOS"))
            && !set
                .extra_jvm_args
                .iter()
                .any(|a| a == "-XstartOnFirstThread")
        {
            set.extra_jvm_args.push("-XstartOnFirstThread".to_string());
        }

        set.jar_mod_paths = resolve_ordered_jarmods(instance_dir, &declared_jarmods);
        Ok(set)
    }

    pub fn apply_to(
        &self,
        base: Option<VersionMetadata>,
        fallback_id: &str,
    ) -> Result<VersionMetadata> {
        let mut meta = base.unwrap_or_else(|| VersionMetadata {
            id: self
                .base_version
                .clone()
                .unwrap_or_else(|| fallback_id.to_string()),
            version_type: self
                .version_type
                .clone()
                .unwrap_or_else(|| "release".to_string()),
            main_class: String::new(),
            inherits_from: None,
            asset_index: None,
            assets: None,
            downloads: None,
            libraries: Vec::new(),
            java_version: None,
            arguments: None,
            minecraft_arguments: None,
        });

        if self.replaces_base_libraries {
            // Prism's `net.minecraft` patch with `"libraries"` replaces Mojang's base
            // library graph (e.g. swapping LWJGL 2 for LWJGL 3 in BTA v8.0.1).
            meta.libraries.clear();
            meta.arguments = None;
            meta.main_class.clear();
        }
        if let Some(ref ai) = self.asset_index {
            meta.asset_index = Some(ai.clone());
            meta.assets = Some(ai.id.clone());
        }
        if let Some(ref vt) = self.version_type {
            meta.version_type = vt.clone();
        }
        if let Some(ref mc) = self.main_class {
            meta.main_class = mc.clone();
        }
        if let Some(ref legacy_args) = self.minecraft_arguments {
            meta.minecraft_arguments = Some(legacy_args.clone());
        }

        meta.libraries.extend(self.libraries.iter().cloned());

        let mut tweakers = self.tweakers.clone();
        if meta.main_class.trim().is_empty() {
            if let Some(manifest_main) = self
                .jar_mod_paths
                .iter()
                .rev()
                .find_map(|p| read_jar_manifest_main_class(p))
            {
                meta.main_class = manifest_main;
            } else if self.traits.iter().any(|t| {
                t.eq_ignore_ascii_case("noapplet") || t.eq_ignore_ascii_case("legacyLaunch")
            }) {
                meta.main_class = "net.minecraft.client.Minecraft".to_string();
            } else if self.applet_class.is_some() {
                meta.main_class = LAUNCHWRAPPER_MAIN_CLASS.to_string();
                if tweakers.is_empty() {
                    tweakers.push(ALPHA_TWEAKER.to_string());
                }
                let has_lw = meta
                    .libraries
                    .iter()
                    .any(|l| l.name.to_ascii_lowercase().contains("launchwrapper"));
                if !has_lw {
                    meta.libraries.push(LibraryEntry {
                        name: LAUNCHWRAPPER_COORD.to_string(),
                        url: Some("https://libraries.minecraft.net/".to_string()),
                        downloads: Some(LibraryDownloads {
                            artifact: Some(DownloadArtifact {
                                path: Some(
                                    "net/minecraft/launchwrapper/1.5/launchwrapper-1.5.jar"
                                        .to_string(),
                                ),
                                sha1: None,
                                size: 0,
                                url: LAUNCHWRAPPER_URL.to_string(),
                            }),
                            classifiers: HashMap::new(),
                        }),
                        rules: Vec::new(),
                        natives: None,
                        clientreq: None,
                    });
                }
            }
        }

        if meta.main_class.trim().is_empty() {
            return Err(MinecraftError::InvalidMetadata(format!(
                "Patched instance '{}' is missing mainClass",
                meta.id
            )));
        }

        if !tweakers.is_empty() {
            match meta.arguments {
                Some(ref mut args) => {
                    for tw in tweakers {
                        args.game
                            .push(ArgumentEntry::Simple("--tweakClass".to_string()));
                        args.game.push(ArgumentEntry::Simple(tw));
                    }
                }
                None => {
                    let mut existing = meta
                        .minecraft_arguments
                        .take()
                        .unwrap_or_else(|| {
                            "${auth_player_name} ${auth_session} --gameDir ${game_directory} --assetsDir ${game_assets}".to_string()
                        });
                    for tw in tweakers {
                        existing.push_str(&format!(" --tweakClass {tw}"));
                    }
                    meta.minecraft_arguments = Some(existing);
                }
            }
        }

        if !self.extra_jvm_args.is_empty() {
            if let Some(ref mut args) = meta.arguments {
                for ja in &self.extra_jvm_args {
                    args.jvm.push(ArgumentEntry::Simple(ja.clone()));
                }
            }
        }

        Ok(meta)
    }

    /// Picks the highest-priority Java major declared in `compatibleJavaMajors` that
    /// our `JavaMajorPolicy` supports, if any.
    pub fn preferred_java_major(&self) -> Option<u32> {
        self.compatible_java_majors
            .iter()
            .copied()
            .find(|&m| m >= 8 && mcw_runtime::JavaMajorPolicy::resolve(m).is_ok())
    }
}

fn read_jar_manifest_main_class(jar_path: &Path) -> Option<String> {
    let file = File::open(jar_path).ok()?;
    let mut archive = ZipArchive::new(io::BufReader::new(file)).ok()?;
    let mut entry = archive.by_name("META-INF/MANIFEST.MF").ok()?;
    let mut raw = String::new();
    entry.read_to_string(&mut raw).ok()?;
    for line in raw.lines() {
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("Main-Class") {
                let main = v.trim();
                if !main.is_empty() {
                    return Some(main.to_string());
                }
            }
        }
    }
    None
}

fn sanitize_filename(raw: &str) -> Option<String> {
    let name = Path::new(raw.trim()).file_name()?.to_str()?.trim();
    if name.is_empty() || name.contains([':', '/', '\\']) || name == "." || name == ".." {
        return None;
    }
    Some(name.to_string())
}

fn resolve_main_jar(lib: &PrismLibrary, instance_dir: &Path) -> Option<ResolvedMainJar> {
    let libs_dir = instance_dir.join("libraries");
    let is_local = lib
        .mmc_hint
        .as_deref()
        .is_some_and(|h| h.eq_ignore_ascii_case("local"));

    if is_local {
        let filename = lib
            .mmc_filename
            .as_deref()
            .and_then(sanitize_filename)
            .or_else(|| {
                lib.downloads
                    .as_ref()
                    .and_then(|d| d.artifact.as_ref())
                    .and_then(|a| a.path.as_deref())
                    .and_then(sanitize_filename)
            })
            .or_else(|| maven_coordinate_to_path(&lib.name).and_then(|p| sanitize_filename(&p)))?;
        let candidate = libs_dir.join(&filename);
        if candidate.is_file() {
            return Some(ResolvedMainJar::Local(candidate));
        }
    }

    if let Some(ref downloads) = lib.downloads {
        if let Some(ref art) = downloads.artifact {
            if !art.url.trim().is_empty() {
                let rel = art
                    .path
                    .clone()
                    .filter(|s| !s.trim().is_empty())
                    .or_else(|| maven_coordinate_to_path(&lib.name))
                    .unwrap_or_else(|| {
                        let fname = art
                            .url
                            .rsplit('/')
                            .next()
                            .and_then(sanitize_filename)
                            .unwrap_or_else(|| "custom-client.jar".to_string());
                        format!("custom/{fname}")
                    });
                return Some(ResolvedMainJar::Remote {
                    url: art.url.clone(),
                    rel_path: rel,
                    sha1: art.sha1.clone(),
                    size: art.size,
                });
            }
        }
    }

    if let Some(ref abs_url) = lib.mmc_absolute_url {
        let url = abs_url.trim();
        if !url.is_empty() {
            let rel = maven_coordinate_to_path(&lib.name).unwrap_or_else(|| {
                let fname = lib
                    .mmc_filename
                    .as_deref()
                    .and_then(sanitize_filename)
                    .or_else(|| url.rsplit('/').next().and_then(sanitize_filename))
                    .unwrap_or_else(|| "custom-client.jar".to_string());
                format!("custom/{fname}")
            });
            return Some(ResolvedMainJar::Remote {
                url: url.to_string(),
                rel_path: rel,
                sha1: None,
                size: 0,
            });
        }
    }

    None
}

fn prism_library_to_entry(lib: &PrismLibrary, instance_libs_dir: &Path) -> Option<LibraryEntry> {
    let is_local = lib
        .mmc_hint
        .as_deref()
        .is_some_and(|h| h.eq_ignore_ascii_case("local"));

    if is_local {
        let fname = lib
            .mmc_filename
            .as_deref()
            .and_then(sanitize_filename)
            .or_else(|| {
                lib.downloads
                    .as_ref()
                    .and_then(|d| d.artifact.as_ref())
                    .and_then(|a| a.path.as_deref())
                    .and_then(sanitize_filename)
            })
            .or_else(|| maven_coordinate_to_path(&lib.name).and_then(|p| sanitize_filename(&p)))?;
        let rel = if instance_libs_dir.join(&fname).is_file() {
            fname
        } else {
            maven_coordinate_to_path(&lib.name).unwrap_or(fname)
        };
        return Some(LibraryEntry {
            name: lib.name.clone(),
            url: None,
            downloads: Some(LibraryDownloads {
                artifact: Some(DownloadArtifact {
                    path: Some(rel),
                    sha1: None,
                    size: 0,
                    url: String::new(),
                }),
                classifiers: HashMap::new(),
            }),
            rules: lib.rules.clone(),
            natives: lib.natives.clone(),
            clientreq: lib.clientreq,
        });
    }

    if let Some(mut downloads) = lib.downloads.clone() {
        if let Some(ref mut art) = downloads.artifact {
            if art.path.as_deref().map(str::trim).is_none_or(str::is_empty) {
                art.path = maven_coordinate_to_path(&lib.name);
            }
            if art.url.trim().is_empty() {
                if let Some(ref abs) = lib.mmc_absolute_url {
                    art.url = abs.trim().to_string();
                } else if let Some(ref rel) = art.path {
                    let base = lib
                        .url
                        .as_deref()
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or("https://libraries.minecraft.net/");
                    art.url = format!("{}/{}", base.trim_end_matches('/'), rel);
                }
            }
        }
        return Some(LibraryEntry {
            name: lib.name.clone(),
            url: lib.url.clone(),
            downloads: Some(downloads),
            rules: lib.rules.clone(),
            natives: lib.natives.clone(),
            clientreq: lib.clientreq,
        });
    }

    if let Some(ref abs_url) = lib.mmc_absolute_url {
        let url = abs_url.trim();
        if !url.is_empty() {
            let rel = maven_coordinate_to_path(&lib.name).unwrap_or_else(|| {
                let fname = lib
                    .mmc_filename
                    .as_deref()
                    .and_then(sanitize_filename)
                    .or_else(|| url.rsplit('/').next().and_then(sanitize_filename))
                    .unwrap_or_else(|| "lib.jar".to_string());
                format!("custom/{fname}")
            });
            return Some(LibraryEntry {
                name: lib.name.clone(),
                url: None,
                downloads: Some(LibraryDownloads {
                    artifact: Some(DownloadArtifact {
                        path: Some(rel),
                        sha1: None,
                        size: 0,
                        url: url.to_string(),
                    }),
                    classifiers: HashMap::new(),
                }),
                rules: lib.rules.clone(),
                natives: lib.natives.clone(),
                clientreq: lib.clientreq,
            });
        }
    }

    let rel = maven_coordinate_to_path(&lib.name)?;
    let base = lib
        .url
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("https://libraries.minecraft.net/");
    Some(LibraryEntry {
        name: lib.name.clone(),
        url: lib.url.clone(),
        downloads: Some(LibraryDownloads {
            artifact: Some(DownloadArtifact {
                url: format!("{}/{}", base.trim_end_matches('/'), rel),
                path: Some(rel),
                sha1: None,
                size: 0,
            }),
            classifiers: HashMap::new(),
        }),
        rules: lib.rules.clone(),
        natives: lib.natives.clone(),
        clientreq: lib.clientreq,
    })
}

fn extract_jarmod_filename(lib: &PrismLibrary) -> Option<String> {
    if let Some(ref f) = lib.mmc_filename {
        if let Some(s) = sanitize_filename(f) {
            return Some(s);
        }
    }
    if let Some(art) = lib.downloads.as_ref().and_then(|d| d.artifact.as_ref()) {
        if let Some(ref p) = art.path {
            if let Some(s) = sanitize_filename(p) {
                return Some(s);
            }
        }
    }
    // Prism uses `org.multimc.jarmods:<id>:1` -> try `<id>.jar` / `<id>.zip` later via fallback
    let parts: Vec<&str> = lib.name.split(':').collect();
    if parts.len() >= 2 && !parts[1].trim().is_empty() {
        return Some(format!("{}.jar", parts[1].trim()));
    }
    None
}

fn is_jarmod_file(path: &Path) -> bool {
    path.is_file()
        && path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("jar") || e.eq_ignore_ascii_case("zip"))
}

fn jarmods_order_path(instance_dir: &Path) -> PathBuf {
    instance_dir.join("jarmods").join("order.json")
}

fn read_jarmods_order(instance_dir: &Path) -> Vec<String> {
    let p = jarmods_order_path(instance_dir);
    fs::read_to_string(p)
        .ok()
        .and_then(|raw| serde_json::from_str::<Vec<String>>(&raw).ok())
        .unwrap_or_default()
}

fn resolve_ordered_jarmods(instance_dir: &Path, declared: &[String]) -> Vec<PathBuf> {
    let dir = instance_dir.join("jarmods");
    if !dir.is_dir() {
        return Vec::new();
    }
    let mut disk_files: Vec<String> = fs::read_dir(&dir)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| is_jarmod_file(p))
        .filter_map(|p| p.file_name().and_then(|n| n.to_str()).map(str::to_string))
        .collect();
    disk_files.sort();

    let mut ordered_names: Vec<String> = Vec::new();
    let order_override = read_jarmods_order(instance_dir);
    let seed = if !order_override.is_empty() {
        order_override.as_slice()
    } else {
        declared
    };
    for name in seed {
        if disk_files.iter().any(|d| d == name) && !ordered_names.contains(name) {
            ordered_names.push(name.clone());
        } else if let Some(stem) = name.strip_suffix(".jar") {
            let zip_alt = format!("{stem}.zip");
            if disk_files.iter().any(|d| d == &zip_alt) && !ordered_names.contains(&zip_alt) {
                ordered_names.push(zip_alt);
            }
        }
    }
    for name in disk_files {
        if !ordered_names.contains(&name) {
            ordered_names.push(name);
        }
    }
    ordered_names.into_iter().map(|n| dir.join(n)).collect()
}

pub fn list_instance_patches(instance_dir: &Path) -> Vec<PatchSummary> {
    PrismPatchSet::load(instance_dir)
        .map(|s| s.summaries)
        .unwrap_or_default()
}

pub fn list_instance_jarmods(instance_dir: &Path) -> Vec<JarModEntry> {
    resolve_ordered_jarmods(instance_dir, &[])
        .into_iter()
        .filter_map(|p| {
            let filename = p.file_name()?.to_str()?.to_string();
            let size_bytes = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
            Some(JarModEntry {
                filename,
                size_bytes,
            })
        })
        .collect()
}

pub fn add_instance_jarmod(instance_dir: &Path, src: &Path) -> Result<String> {
    let fname = src
        .file_name()
        .and_then(|n| n.to_str())
        .and_then(sanitize_filename)
        .ok_or_else(|| MinecraftError::InvalidMetadata("Invalid JarMod filename".to_string()))?;
    let lower = fname.to_ascii_lowercase();
    if !lower.ends_with(".jar") && !lower.ends_with(".zip") {
        return Err(MinecraftError::InvalidMetadata(
            "JarMod must be a .jar or .zip file".to_string(),
        ));
    }
    let dir = instance_dir.join("jarmods");
    fs::create_dir_all(&dir)?;
    let dest = LauncherPaths::safe_join_relative(&dir, &fname)?;
    fs::copy(src, &dest)?;

    let mut order: Vec<String> = list_instance_jarmods(instance_dir)
        .into_iter()
        .map(|e| e.filename)
        .collect();
    if !order.contains(&fname) {
        order.push(fname.clone());
    }
    let _ = atomic_write_json(&jarmods_order_path(instance_dir), &order);
    Ok(fname)
}

pub fn remove_instance_jarmod(instance_dir: &Path, filename: &str) -> Result<()> {
    let clean = sanitize_filename(filename)
        .ok_or_else(|| MinecraftError::InvalidMetadata("Invalid JarMod filename".to_string()))?;
    let dir = instance_dir.join("jarmods");
    let target = LauncherPaths::safe_join_relative(&dir, &clean)?;
    if target.is_file() {
        fs::remove_file(&target)?;
    }
    let order: Vec<String> = list_instance_jarmods(instance_dir)
        .into_iter()
        .map(|e| e.filename)
        .filter(|n| n != &clean)
        .collect();
    let _ = atomic_write_json(&jarmods_order_path(instance_dir), &order);
    Ok(())
}

pub fn reorder_instance_jarmod(instance_dir: &Path, index: usize, delta: isize) -> Result<()> {
    let mut order: Vec<String> = list_instance_jarmods(instance_dir)
        .into_iter()
        .map(|e| e.filename)
        .collect();
    if index >= order.len() {
        return Ok(());
    }
    let target = (index as isize + delta).clamp(0, order.len().saturating_sub(1) as isize) as usize;
    if target == index {
        return Ok(());
    }
    let item = order.remove(index);
    order.insert(target, item);
    atomic_write_json(&jarmods_order_path(instance_dir), &order)?;
    Ok(())
}

fn sha256_file(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn safe_jar_entry_name(raw: &str, strip_all_meta_inf: bool) -> Option<(String, bool)> {
    let normalized = raw.replace('\\', "/");
    let trimmed = normalized.trim();
    if trimmed.is_empty() {
        return None;
    }
    let is_dir = trimmed.ends_with('/');
    let mut parts = Vec::new();
    for comp in Path::new(trimmed).components() {
        match comp {
            Component::Normal(p) => {
                let s = p.to_string_lossy();
                if s.contains(':') {
                    return None;
                }
                parts.push(s.into_owned());
            }
            _ => return None,
        }
    }
    if parts.is_empty() {
        return None;
    }
    if parts[0].eq_ignore_ascii_case("META-INF") {
        if strip_all_meta_inf {
            return None;
        }
        if !is_dir && parts.len() == 2 {
            let upper = parts[1].to_ascii_uppercase();
            if upper.starts_with("SIG-")
                || upper.ends_with(".SF")
                || upper.ends_with(".DSA")
                || upper.ends_with(".RSA")
                || upper.ends_with(".EC")
            {
                return None;
            }
        }
    }
    let joined = parts.join("/");
    let clean = if is_dir { format!("{joined}/") } else { joined };
    Some((clean, is_dir))
}

/// Deterministically merges ordered `jarmods` over `base_client_jar`, preserving directory
/// entries (needed by BTA resource scanners), stripping all `META-INF/*` from `base_client_jar`
/// (matching Prism `MMCZip::createModdedJar`), and stripping only signature files from jarmods.
/// Later entries in `jarmods` override earlier ones; all override `base_client_jar`.
/// Cached inside `cache_dir` keyed by SHA-256 of `(format version, base_client_jar, ordered jarmods[])`.
pub fn merge_jarmods(
    base_client_jar: &Path,
    jarmods: &[PathBuf],
    cache_dir: &Path,
) -> Result<PathBuf> {
    let active: Vec<&PathBuf> = jarmods.iter().filter(|p| p.is_file()).collect();
    if active.is_empty() {
        return Ok(base_client_jar.to_path_buf());
    }

    let mut key_hasher = Sha256::new();
    key_hasher.update(b"jarmod-merge-v2\0");
    key_hasher.update(sha256_file(base_client_jar)?.as_bytes());
    for jm in &active {
        let name = jm.file_name().and_then(|n| n.to_str()).unwrap_or("");
        key_hasher.update(b"\0");
        key_hasher.update(name.as_bytes());
        key_hasher.update(b"\0");
        key_hasher.update(sha256_file(jm)?.as_bytes());
    }
    let full_hex = format!("{:x}", key_hasher.finalize());
    let short_hash = &full_hex[..16];

    fs::create_dir_all(cache_dir)?;
    let out_path = cache_dir.join(format!("patched-client-{short_hash}.jar"));
    if out_path.is_file()
        && fs::metadata(&out_path)
            .map(|m| m.len() > 0)
            .unwrap_or(false)
    {
        return Ok(out_path);
    }

    // Prune stale patched-client-*.jar files inside this instance cache directory.
    if let Ok(entries) = fs::read_dir(cache_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p != out_path {
                if let Some(n) = p.file_name().and_then(|s| s.to_str()) {
                    if n.starts_with("patched-client-") && n.ends_with(".jar") {
                        let _ = fs::remove_file(&p);
                    }
                }
            }
        }
    }

    let tmp_path = cache_dir.join(format!("patched-client-{short_hash}.jar.tmp"));
    let out_file = File::create(&tmp_path)?;
    let mut writer = ZipWriter::new(io::BufWriter::with_capacity(64 * 1024, out_file));
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut seen: HashSet<String> = HashSet::new();

    // Write highest priority first: reversed jarmods (keep manifest/services, strip sigs),
    // then base client JAR last (strip all META-INF/*).
    let sources: Vec<(&Path, bool)> = active
        .iter()
        .rev()
        .map(|p| (p.as_path(), false))
        .chain(std::iter::once((base_client_jar, true)))
        .collect();

    for (src_path, strip_all_meta_inf) in sources {
        let src_file = File::open(src_path)?;
        let mut archive = ZipArchive::new(io::BufReader::new(src_file))?;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i)?;
            let Some((clean_name, is_dir)) = safe_jar_entry_name(entry.name(), strip_all_meta_inf)
            else {
                continue;
            };
            if !seen.insert(clean_name.clone()) {
                continue;
            }
            if is_dir {
                writer.add_directory(&clean_name, opts)?;
            } else {
                writer.start_file(&clean_name, opts)?;
                io::copy(&mut entry, &mut writer)?;
            }
        }
    }
    writer.finish()?;
    fs::rename(&tmp_path, &out_path)?;
    Ok(out_path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::tempdir;

    fn write_zip(path: &Path, entries: &[(&str, &[u8])]) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        let file = File::create(path).unwrap();
        let mut writer = ZipWriter::new(file);
        let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        for (name, data) in entries {
            writer.start_file(*name, opts).unwrap();
            writer.write_all(data).unwrap();
        }
        writer.finish().unwrap();
    }

    #[test]
    fn parses_bta_style_onesix_patches_and_protects_asset_index() {
        let dir = tempdir().unwrap();
        let inst = dir.path();
        fs::create_dir_all(inst.join("patches")).unwrap();
        fs::create_dir_all(inst.join("libraries")).unwrap();
        fs::create_dir_all(inst.join("jarmods")).unwrap();
        fs::write(inst.join("libraries/local-fix.jar"), b"jar").unwrap();
        fs::write(inst.join("jarmods/bta.jar"), b"mod").unwrap();

        fs::write(
            inst.join("mmc-pack.json"),
            r#"{
                "components": [
                    { "uid": "net.minecraft", "version": "b1.7.3", "cachedName": "Minecraft" },
                    { "uid": "custom.mod", "version": "1.0", "cachedName": "Custom" }
                ]
            }"#,
        )
        .unwrap();

        fs::write(
            inst.join("patches/net.minecraft.json"),
            r#"{
                "uid": "net.minecraft",
                "version": "b1.7.3",
                "mainJar": {
                    "name": "net.betterthanadventure:bta-client:7.2_01",
                    "MMC-absoluteUrl": "https://example.invalid/bta-7.2_01.jar"
                },
                "compatibleJavaMajors": [17, 8],
                "assetIndex": {
                    "id": "pre-1.6",
                    "sha1": "abc",
                    "size": 10,
                    "url": "https://example.invalid/pre-1.6.json"
                },
                "+libraries": [
                    { "name": "local:fix:1.0", "MMC-hint": "local", "MMC-filename": "local-fix.jar" }
                ],
                "+tweakers": ["com.example.Tweaker"],
                "+jvmArgs": ["-Dbta.test=1"],
                "jarMods": [
                    { "name": "org.multimc.jarmods:bta:1", "MMC-filename": "bta.jar" }
                ]
            }"#,
        )
        .unwrap();

        // Non-net.minecraft patch must NOT overwrite assetIndex.
        fs::write(
            inst.join("patches/custom.mod.json"),
            r#"{
                "uid": "custom.mod",
                "appletClass": "net.minecraft.client.MinecraftApplet",
                "assetIndex": {
                    "id": "evil",
                    "sha1": "bad",
                    "size": 1,
                    "url": "https://evil.invalid/bad.json"
                }
            }"#,
        )
        .unwrap();

        let patch_set = PrismPatchSet::load(inst).unwrap();
        assert_eq!(patch_set.preferred_java_major(), Some(17));
        assert_eq!(
            patch_set.asset_index.as_ref().map(|a| a.id.as_str()),
            Some("pre-1.6")
        );
        assert!(matches!(
            patch_set.custom_main_jar,
            Some(ResolvedMainJar::Remote { ref url, .. }) if url == "https://example.invalid/bta-7.2_01.jar"
        ));
        assert_eq!(patch_set.jar_mod_paths.len(), 1);
        assert_eq!(patch_set.extra_jvm_args, vec!["-Dbta.test=1"]);

        let merged = patch_set.apply_to(None, "bta-7.2_01").unwrap();
        assert_eq!(merged.main_class, LAUNCHWRAPPER_MAIN_CLASS);
        assert!(merged
            .libraries
            .iter()
            .any(|l| l.name == LAUNCHWRAPPER_COORD));
        assert!(merged
            .minecraft_arguments
            .as_deref()
            .unwrap_or("")
            .contains("--tweakClass com.example.Tweaker"));
    }

    #[test]
    fn merges_jarmods_deterministically_strips_meta_inf_and_hits_cache() {
        let dir = tempdir().unwrap();
        let base = dir.path().join("base.jar");
        let jm1 = dir.path().join("01-first.jar");
        let jm2 = dir.path().join("02-second.jar");
        let cache = dir.path().join("cache");

        write_zip(
            &base,
            &[
                ("META-INF/MANIFEST.MF", b"base-manifest"),
                ("META-INF/MOJANG_C.DSA", b"sig"),
                ("a.class", b"base"),
                ("b.class", b"base"),
            ],
        );
        write_zip(
            &jm1,
            &[
                ("assets/minecraft/textures/block/", b""),
                ("a.class", b"mod1"),
                ("c.class", b"mod1"),
            ],
        );
        write_zip(
            &jm2,
            &[
                ("META-INF/MANIFEST.MF", b"mod-manifest"),
                ("META-INF/MOJANG_C.DSA", b"sig"),
                ("a.class", b"mod2"),
            ],
        );

        let merged1 = merge_jarmods(&base, &[jm1.clone(), jm2.clone()], &cache).unwrap();
        assert!(merged1.is_file());

        let mut archive = ZipArchive::new(File::open(&merged1).unwrap()).unwrap();
        let names: Vec<String> = (0..archive.len())
            .map(|i| archive.by_index(i).unwrap().name().to_string())
            .collect();
        assert!(names
            .iter()
            .any(|n| n == "assets/minecraft/textures/block/"));
        assert!(!names.iter().any(|n| n.ends_with(".DSA")));

        let read_entry = |arc: &mut ZipArchive<File>, name: &str| {
            let mut s = Vec::new();
            arc.by_name(name).unwrap().read_to_end(&mut s).unwrap();
            s
        };
        assert_eq!(
            read_entry(&mut archive, "META-INF/MANIFEST.MF"),
            b"mod-manifest"
        );
        assert_eq!(read_entry(&mut archive, "a.class"), b"mod2");
        assert_eq!(read_entry(&mut archive, "b.class"), b"base");
        assert_eq!(read_entry(&mut archive, "c.class"), b"mod1");

        // Second call hits cache and returns identical path.
        let merged2 = merge_jarmods(&base, &[jm1, jm2], &cache).unwrap();
        assert_eq!(merged1, merged2);
    }

    #[test]
    fn jarmod_ui_helpers_add_reorder_and_remove() {
        let dir = tempdir().unwrap();
        let inst = dir.path().join("inst");
        let src_a = dir.path().join("a.jar");
        let src_b = dir.path().join("b.jar");
        fs::write(&src_a, b"aaa").unwrap();
        fs::write(&src_b, b"bbb").unwrap();

        add_instance_jarmod(&inst, &src_a).unwrap();
        add_instance_jarmod(&inst, &src_b).unwrap();
        let list = list_instance_jarmods(&inst);
        assert_eq!(
            list.iter().map(|e| e.filename.as_str()).collect::<Vec<_>>(),
            vec!["a.jar", "b.jar"]
        );

        reorder_instance_jarmod(&inst, 1, -1).unwrap();
        let list2 = list_instance_jarmods(&inst);
        assert_eq!(
            list2
                .iter()
                .map(|e| e.filename.as_str())
                .collect::<Vec<_>>(),
            vec!["b.jar", "a.jar"]
        );

        remove_instance_jarmod(&inst, "b.jar").unwrap();
        let list3 = list_instance_jarmods(&inst);
        assert_eq!(
            list3
                .iter()
                .map(|e| e.filename.as_str())
                .collect::<Vec<_>>(),
            vec!["a.jar"]
        );
    }

    #[test]
    fn replaces_mojang_lwjgl2_and_resolves_bta_main_class_from_jarmod_manifest() {
        let dir = tempdir().unwrap();
        let inst = dir.path();
        fs::create_dir_all(inst.join("patches")).unwrap();
        write_zip(
            &inst.join("jarmods/bta.jar"),
            &[(
                "META-INF/MANIFEST.MF",
                b"Manifest-Version: 1.0\r\nMain-Class: net.minecraft.client.Minecraft\r\n",
            )],
        );
        fs::write(
            inst.join("mmc-pack.json"),
            r#"{
                "components": [
                    { "uid": "org.lwjgl", "version": "3.3.3", "cachedName": "LWJGL 3" },
                    { "uid": "net.minecraft", "version": "b1.7.3", "cachedName": "Minecraft" },
                    { "uid": "custom.jarmod.bta", "version": "8_0_1", "cachedName": "BTA" }
                ]
            }"#,
        )
        .unwrap();
        fs::write(
            inst.join("patches/org.lwjgl.json"),
            r#"{
                "uid": "org.lwjgl",
                "libraries": [
                    {
                        "name": "org.lwjgl:lwjgl:3.3.3",
                        "downloads": {
                            "artifact": { "url": "https://libraries.minecraft.net/org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar" }
                        }
                    }
                ]
            }"#,
        )
        .unwrap();
        fs::write(
            inst.join("patches/net.minecraft.json"),
            r#"{
                "uid": "net.minecraft",
                "version": "b1.7.3",
                "type": "old_beta",
                "+traits": ["texturepacks", "noapplet", "legacyLaunch"],
                "compatibleJavaMajors": [17],
                "minecraftArguments": "--username ${auth_player_name} --session ${auth_session} --gameDir ${game_directory} --uuid ${auth_uuid}",
                "libraries": [
                    { "name": "com.github.Better-than-Adventure:legacy-lwjgl3:1.0.6", "url": "https://jitpack.io/" }
                ]
            }"#,
        )
        .unwrap();
        fs::write(
            inst.join("patches/custom.jarmod.bta.json"),
            r#"{
                "uid": "custom.jarmod.bta",
                "jarMods": [
                    { "name": "custom.jarmods:bta:1", "MMC-filename": "bta.jar", "MMC-hint": "local" }
                ]
            }"#,
        )
        .unwrap();

        let mojang_b173 = VersionMetadata {
            id: "b1.7.3".to_string(),
            version_type: "old_beta".to_string(),
            main_class: "net.minecraft.launchwrapper.Launch".to_string(),
            inherits_from: None,
            asset_index: Some(AssetIndexInfo {
                id: "pre-1.6".to_string(),
                sha1: "abc".to_string(),
                size: 123,
                total_size: 456,
                url: "https://example.invalid/pre-1.6.json".to_string(),
            }),
            assets: Some("pre-1.6".to_string()),
            downloads: None,
            libraries: vec![LibraryEntry {
                name: "org.lwjgl.lwjgl:lwjgl:2.9.0".to_string(),
                url: None,
                downloads: None,
                rules: Vec::new(),
                natives: None,
                clientreq: None,
            }],
            java_version: None,
            arguments: None,
            minecraft_arguments: Some("${auth_player_name} ${auth_session}".to_string()),
        };

        let patch_set = PrismPatchSet::load(inst).unwrap();
        assert_eq!(patch_set.preferred_java_major(), Some(17));
        assert!(patch_set.replaces_base_libraries);

        let merged = patch_set.apply_to(Some(mojang_b173), "b1.7.3").unwrap();
        assert_eq!(merged.main_class, "net.minecraft.client.Minecraft");
        assert_eq!(
            merged.asset_index.as_ref().map(|a| a.id.as_str()),
            Some("pre-1.6")
        );
        assert!(
            !merged
                .libraries
                .iter()
                .any(|l| l.name.starts_with("org.lwjgl.lwjgl:")),
            "Mojang LWJGL 2 must be replaced when net.minecraft patch declares libraries"
        );
        assert!(merged
            .libraries
            .iter()
            .any(|l| l.name == "org.lwjgl:lwjgl:3.3.3"));
        assert!(merged
            .libraries
            .iter()
            .any(|l| l.name == "com.github.Better-than-Adventure:legacy-lwjgl3:1.0.6"));
    }
}
