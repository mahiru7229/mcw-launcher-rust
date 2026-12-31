// shortcut: JRE 8/17 and MobileGlues use direct GitHub release URLs; pin SHA-256 manifests once mirrored on MCW CDN

use mcw_net::{DownloadClient, DownloadRequest};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter};
use std::path::{Component, Path, PathBuf};
use zip::ZipArchive;

pub const JRE8_UNIVERSAL_URL: &str = "https://raw.githubusercontent.com/ZalithLauncher/ZalithLauncher2/main/ZalithLauncher/src/main/assets/runtimes/jre-8/universal.tar.xz";
pub const JRE8_BIN_ARM64_URL: &str = "https://raw.githubusercontent.com/ZalithLauncher/ZalithLauncher2/main/ZalithLauncher/src/main/assets/runtimes/jre-8/bin-arm64.tar.xz";
pub const JRE17_UNIVERSAL_URL: &str = "https://raw.githubusercontent.com/ZalithLauncher/ZalithLauncher2/main/ZalithLauncher/src/main/assets/runtimes/jre-17/universal.tar.xz";
pub const JRE17_BIN_ARM64_URL: &str = "https://raw.githubusercontent.com/ZalithLauncher/ZalithLauncher2/main/ZalithLauncher/src/main/assets/runtimes/jre-17/bin-arm64.tar.xz";
pub const JRE21_UNIVERSAL_URL: &str = "https://raw.githubusercontent.com/ZalithLauncher/ZalithLauncher2/main/ZalithLauncher/src/main/assets/runtimes/jre-21/universal.tar.xz";
pub const JRE21_BIN_ARM64_URL: &str = "https://raw.githubusercontent.com/ZalithLauncher/ZalithLauncher2/main/ZalithLauncher/src/main/assets/runtimes/jre-21/bin-arm64.tar.xz";
pub const JRE25_UNIVERSAL_URL: &str = "https://raw.githubusercontent.com/ZalithLauncher/ZalithLauncher2/main/ZalithLauncher/src/main/assets/runtimes/jre-25/universal.tar.xz";
pub const JRE25_BIN_ARM64_URL: &str = "https://raw.githubusercontent.com/ZalithLauncher/ZalithLauncher2/main/ZalithLauncher/src/main/assets/runtimes/jre-25/bin-arm64.tar.xz";
pub const MOBILEGLUES_LATEST_API: &str =
    "https://api.github.com/repos/MobileGL-Dev/MobileGlues-release/releases/latest";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledAndroidJre {
    pub name: String,
    pub major: u32,
    pub root_dir: String,
    pub libjli_path: String,
    pub lib_dirs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledRenderer {
    pub name: String,
    pub lib_path: String,
    pub lib_dir: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AndroidLwjglStatus {
    pub installed: bool,
    pub jar_paths: Vec<String>,
    pub native_dir: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AndroidRuntimeStatus {
    pub jres: Vec<InstalledAndroidJre>,
    pub renderers: Vec<InstalledRenderer>,
    pub lwjgl: AndroidLwjglStatus,
}

pub fn android_runtimes_dir(runtimes_root: &Path) -> PathBuf {
    runtimes_root.join("android")
}

fn sanitize_label(raw: &str, fallback: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches(['-', '.']);
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.to_string()
    }
}

fn parse_jre_major(jre_dir: &Path, name: &str) -> u32 {
    if let Ok(raw) = fs::read_to_string(jre_dir.join("release")) {
        for line in raw.lines() {
            if let Some(val) = line.trim().strip_prefix("JAVA_VERSION=") {
                let ver = val.trim().trim_matches(['"', '\'']);
                let mut parts = ver.split(['.', '_', '-', '+']);
                if let Some(Ok(first)) = parts.next().map(str::parse::<u32>) {
                    if first == 1 {
                        if let Some(Ok(second)) = parts.next().map(str::parse::<u32>) {
                            return second;
                        }
                    } else if first >= 7 {
                        return first;
                    }
                }
            }
        }
    }
    let low = name.to_ascii_lowercase();
    for m in [25, 21, 17, 16, 11, 8] {
        if low.contains(&m.to_string()) {
            return m;
        }
    }
    0
}

fn find_jre_entry(jre_dir: &Path, name: String) -> Option<InstalledAndroidJre> {
    let libjli = [
        jre_dir.join("lib").join("libjli.so"),
        jre_dir.join("lib").join("jli").join("libjli.so"),
        jre_dir.join("lib").join("aarch64").join("libjli.so"),
        jre_dir
            .join("lib")
            .join("aarch64")
            .join("jli")
            .join("libjli.so"),
    ]
    .into_iter()
    .find(|p| p.is_file())?;

    // OpenJDK CreateExecutionEnvironment checks that LD_LIBRARY_PATH starts with
    // "<jvm_dir>:<jre_lib_dir>" (e.g. lib/server:lib); wrong order triggers execv(bin/java).
    let candidates: &[&str] = if jre_dir.join("lib").join("server").is_dir() {
        &["lib/server", "lib", "lib/jli"]
    } else if jre_dir.join("lib").join("aarch64").join("server").is_dir() {
        &[
            "lib/aarch64/server",
            "lib/aarch64",
            "lib/aarch64/jli",
            "lib",
        ]
    } else {
        &[
            "lib/server",
            "lib",
            "lib/jli",
            "lib/aarch64/server",
            "lib/aarch64",
            "lib/aarch64/jli",
        ]
    };
    let lib_dirs: Vec<String> = candidates
        .iter()
        .map(|rel| rel.split('/').fold(jre_dir.to_path_buf(), |p, s| p.join(s)))
        .filter(|p| p.is_dir())
        .map(|p| p.to_string_lossy().into_owned())
        .collect();

    Some(InstalledAndroidJre {
        major: parse_jre_major(jre_dir, &name),
        name,
        root_dir: jre_dir.to_string_lossy().into_owned(),
        libjli_path: libjli.to_string_lossy().into_owned(),
        lib_dirs,
    })
}

pub fn scan_runtimes(runtimes_root: &Path) -> AndroidRuntimeStatus {
    scan_runtimes_with_native_dir(runtimes_root, None)
}

pub fn scan_runtimes_with_native_dir(
    runtimes_root: &Path,
    app_native_lib_dir: Option<&Path>,
) -> AndroidRuntimeStatus {
    let base = android_runtimes_dir(runtimes_root);
    let mut jres = Vec::new();
    if let Ok(rd) = fs::read_dir(base.join("jre")) {
        for entry in rd.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if let Some(info) = find_jre_entry(&path, name) {
                    jres.push(info);
                }
            }
        }
    }
    jres.sort_by_key(|j| (j.major, j.name.clone()));

    let mut renderers = Vec::new();
    if let Ok(rd) = fs::read_dir(base.join("renderers")) {
        for entry in rd.flatten() {
            let dir = entry.path();
            if !dir.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(files) = fs::read_dir(&dir) else {
                continue;
            };
            let mut sos: Vec<PathBuf> = files
                .flatten()
                .map(|f| f.path())
                .filter(|p| {
                    p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("so"))
                })
                .collect();
            sos.sort();
            if let Some(primary) = sos
                .iter()
                .find(|p| {
                    let fname = p
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    fname.contains("mobileglues") || fname.contains("gl4es") || fname.contains("gl")
                })
                .or_else(|| sos.first())
            {
                renderers.push(InstalledRenderer {
                    name,
                    lib_path: primary.to_string_lossy().into_owned(),
                    lib_dir: dir.to_string_lossy().into_owned(),
                });
            }
        }
    }
    renderers.sort_by(|a, b| a.name.cmp(&b.name));

    let lwjgl_dir = base.join("lwjgl");
    let mut jar_paths = Vec::new();
    let mut has_so = false;
    if let Ok(rd) = fs::read_dir(&lwjgl_dir) {
        for entry in rd.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            match p.extension().and_then(|e| e.to_str()) {
                Some(ext) if ext.eq_ignore_ascii_case("jar") => {
                    jar_paths.push(p.to_string_lossy().into_owned());
                }
                Some(ext) if ext.eq_ignore_ascii_case("so") => has_so = true,
                _ => {}
            }
        }
    }
    if !has_so {
        if let Some(native_dir) = app_native_lib_dir {
            if let Ok(rd) = fs::read_dir(native_dir) {
                has_so = rd.flatten().any(|entry| {
                    let fname = entry.file_name().to_string_lossy().to_ascii_lowercase();
                    entry.path().is_file()
                        && fname.starts_with("liblwjgl")
                        && fname.ends_with(".so")
                });
            }
        }
    }
    jar_paths.sort();

    AndroidRuntimeStatus {
        jres,
        renderers,
        lwjgl: AndroidLwjglStatus {
            installed: !jar_paths.is_empty() && has_so,
            jar_paths,
            native_dir: lwjgl_dir.to_string_lossy().into_owned(),
        },
    }
}

pub fn select_best_jre_with_fallback(
    jres: &[InstalledAndroidJre],
    required_major: u32,
    prefer_latest: bool,
) -> Option<&InstalledAndroidJre> {
    if jres.is_empty() {
        return None;
    }
    if prefer_latest {
        return jres.iter().max_by_key(|j| (j.major, &j.name));
    }
    jres.iter()
        .find(|j| j.major == required_major)
        .or_else(|| {
            jres.iter()
                .filter(|j| j.major >= required_major)
                .min_by_key(|j| (j.major, &j.name))
        })
        .or_else(|| jres.iter().max_by_key(|j| (j.major, &j.name)))
}

fn safe_relative_path(raw: &Path) -> Result<PathBuf, String> {
    let mut out = PathBuf::new();
    for comp in raw.components() {
        match comp {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            _ => {
                return Err(format!("Unsafe path in archive: {}", raw.to_string_lossy()));
            }
        }
    }
    Ok(out)
}

fn mark_executable_if_needed(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let is_so = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("so"));
        let in_bin = path.components().any(|c| c.as_os_str() == "bin");
        if is_so || in_bin {
            if let Ok(meta) = fs::metadata(path) {
                let mut perms = meta.permissions();
                perms.set_mode(0o755);
                let _ = fs::set_permissions(path, perms);
            }
        }
    }
    #[cfg(not(unix))]
    let _ = path;
}

fn unwrap_single_subdir(dest_dir: &Path) -> Result<(), String> {
    if dest_dir.join("lib").is_dir() {
        return Ok(());
    }
    let entries: Vec<PathBuf> = fs::read_dir(dest_dir)
        .map_err(|e| e.to_string())?
        .flatten()
        .map(|e| e.path())
        .collect();
    if entries.len() != 1 || !entries[0].is_dir() {
        return Ok(());
    }
    let inner = entries[0].clone();
    let inner_items: Vec<_> = fs::read_dir(&inner)
        .map_err(|e| e.to_string())?
        .flatten()
        .collect();
    for item in inner_items {
        let target = dest_dir.join(item.file_name());
        fs::rename(item.path(), target).map_err(|e| e.to_string())?;
    }
    let _ = fs::remove_dir_all(&inner);
    Ok(())
}

fn extract_tar_file(tar_path: &Path, dest_dir: &Path) -> Result<(), String> {
    let file = File::open(tar_path).map_err(|e| e.to_string())?;
    extract_tar_reader(BufReader::with_capacity(64 * 1024, file), dest_dir)
}

fn resolve_safe_link_target(entry_rel: &Path, link: &Path) -> Result<PathBuf, String> {
    if link.is_absolute()
        || link
            .components()
            .any(|c| matches!(c, Component::RootDir | Component::Prefix(_)))
    {
        return Err(format!(
            "Unsafe symlink target in archive: {}",
            link.to_string_lossy()
        ));
    }
    let mut stack: Vec<&std::ffi::OsStr> = entry_rel
        .parent()
        .unwrap_or_else(|| Path::new(""))
        .components()
        .filter_map(|c| match c {
            Component::Normal(part) => Some(part),
            _ => None,
        })
        .collect();
    for comp in link.components() {
        match comp {
            Component::CurDir => {}
            Component::Normal(part) => stack.push(part),
            Component::ParentDir => {
                if stack.pop().is_none() {
                    return Err(format!(
                        "Unsafe symlink target in archive: {}",
                        link.to_string_lossy()
                    ));
                }
            }
            Component::RootDir | Component::Prefix(_) => {
                return Err(format!(
                    "Unsafe symlink target in archive: {}",
                    link.to_string_lossy()
                ));
            }
        }
    }
    let mut resolved = PathBuf::new();
    for part in stack {
        resolved.push(part);
    }
    Ok(resolved)
}

fn extract_tar_reader<R: io::Read>(reader: R, dest_dir: &Path) -> Result<(), String> {
    let mut archive = tar::Archive::new(reader);
    let entries = archive.entries().map_err(|e| e.to_string())?;
    for entry_res in entries {
        let mut entry = entry_res.map_err(|e| e.to_string())?;
        let raw_path = entry.path().map_err(|e| e.to_string())?.into_owned();
        let rel = safe_relative_path(&raw_path)?;
        if rel.as_os_str().is_empty() {
            continue;
        }
        let target = dest_dir.join(&rel);
        let entry_type = entry.header().entry_type();
        if entry_type.is_symlink() || entry_type.is_hard_link() {
            if let Ok(Some(link)) = entry.link_name() {
                let link_owned = link.into_owned();
                resolve_safe_link_target(&rel, &link_owned)?;
                #[cfg(unix)]
                if entry_type.is_symlink() {
                    if let Some(parent) = target.parent() {
                        let _ = fs::create_dir_all(parent);
                    }
                    if target.exists() || target.symlink_metadata().is_ok() {
                        let _ = fs::remove_file(&target);
                    }
                    let _ = std::os::unix::fs::symlink(&link_owned, &target);
                }
            }
            continue;
        }
        if entry_type.is_dir() {
            fs::create_dir_all(&target).map_err(|e| e.to_string())?;
            continue;
        }
        if entry_type.is_file() {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut out = BufWriter::with_capacity(
                64 * 1024,
                File::create(&target).map_err(|e| e.to_string())?,
            );
            io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
            mark_executable_if_needed(&target);
        }
    }
    Ok(())
}

pub fn extract_archive_safe(archive_path: &Path, dest_dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dest_dir).map_err(|e| e.to_string())?;
    let lower = archive_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    if lower.ends_with(".tar.xz") || lower.ends_with(".txz") {
        // Decompress to a temp .tar file on disk so mobile RAM stays low.
        let tmp_tar = dest_dir
            .parent()
            .unwrap_or(dest_dir)
            .join(format!(".mcw-tmp-{}.tar", std::process::id()));
        let res = (|| -> Result<(), String> {
            {
                let src = File::open(archive_path).map_err(|e| e.to_string())?;
                let dst = File::create(&tmp_tar).map_err(|e| e.to_string())?;
                let mut reader = BufReader::with_capacity(64 * 1024, src);
                let mut writer = BufWriter::with_capacity(64 * 1024, dst);
                lzma_rs::xz_decompress(&mut reader, &mut writer)
                    .map_err(|e| format!("XZ decompression failed: {e}"))?;
            }
            extract_tar_file(&tmp_tar, dest_dir)
        })();
        let _ = fs::remove_file(&tmp_tar);
        res?;
    } else if lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
        let src = File::open(archive_path).map_err(|e| e.to_string())?;
        let gz = flate2::read::GzDecoder::new(BufReader::with_capacity(64 * 1024, src));
        extract_tar_reader(gz, dest_dir)?;
    } else {
        let src = File::open(archive_path).map_err(|e| e.to_string())?;
        let mut zip = ZipArchive::new(BufReader::with_capacity(64 * 1024, src))
            .map_err(|e| format!("Invalid zip archive: {e}"))?;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
            let normalized = entry.name().replace('\\', "/");
            let rel = safe_relative_path(Path::new(&normalized))?;
            if rel.as_os_str().is_empty() {
                continue;
            }
            let target = dest_dir.join(&rel);
            if entry.is_dir() {
                fs::create_dir_all(&target).map_err(|e| e.to_string())?;
                continue;
            }
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut out = BufWriter::with_capacity(
                64 * 1024,
                File::create(&target).map_err(|e| e.to_string())?,
            );
            io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
            mark_executable_if_needed(&target);
        }
    }

    unwrap_single_subdir(dest_dir)
}

pub fn extract_apk_arm64_libs(apk_path: &Path, dest_dir: &Path) -> Result<Vec<PathBuf>, String> {
    fs::create_dir_all(dest_dir).map_err(|e| e.to_string())?;
    let file = File::open(apk_path).map_err(|e| e.to_string())?;
    let mut zip = ZipArchive::new(BufReader::with_capacity(64 * 1024, file))
        .map_err(|e| format!("Invalid APK archive: {e}"))?;
    let mut extracted = Vec::new();
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
        let name = entry.name().replace('\\', "/");
        let Some(rest) = name.strip_prefix("lib/arm64-v8a/") else {
            continue;
        };
        if rest.is_empty() || rest.contains('/') || !rest.to_ascii_lowercase().ends_with(".so") {
            continue;
        }
        let dest = dest_dir.join(rest);
        let mut out =
            BufWriter::with_capacity(64 * 1024, File::create(&dest).map_err(|e| e.to_string())?);
        io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
        mark_executable_if_needed(&dest);
        extracted.push(dest);
    }
    Ok(extracted)
}

async fn install_split_jre(
    runtimes_root: &Path,
    client: &DownloadClient,
    major: u32,
    universal_url: &str,
    bin_url: &str,
) -> Result<InstalledAndroidJre, String> {
    let base = android_runtimes_dir(runtimes_root).join("jre");
    fs::create_dir_all(&base).map_err(|e| e.to_string())?;
    let univ_archive = base.join(format!(".download-jre-{major}-universal.tar.xz"));
    let bin_archive = base.join(format!(".download-jre-{major}-bin-arm64.tar.xz"));
    let dest_dir = base.join(format!("jre-{major}"));

    client
        .download_file(&DownloadRequest::new(universal_url, &univ_archive))
        .await
        .map_err(|e| format!("Failed downloading Android JRE {major} universal archive: {e}"))?;
    if let Err(err) = client
        .download_file(&DownloadRequest::new(bin_url, &bin_archive))
        .await
    {
        let _ = fs::remove_file(&univ_archive);
        return Err(format!(
            "Failed downloading Android JRE {major} arm64 binary archive: {err}"
        ));
    }

    if dest_dir.exists() {
        let _ = fs::remove_dir_all(&dest_dir);
    }
    let res = extract_archive_safe(&univ_archive, &dest_dir)
        .and_then(|()| extract_archive_safe(&bin_archive, &dest_dir));
    let _ = fs::remove_file(&univ_archive);
    let _ = fs::remove_file(&bin_archive);
    res?;

    find_jre_entry(&dest_dir, format!("jre-{major}")).ok_or_else(|| {
        let _ = fs::remove_dir_all(&dest_dir);
        format!("Downloaded split JRE {major} archive did not contain libjli.so")
    })
}

pub async fn install_jre(
    runtimes_root: &Path,
    client: &DownloadClient,
    major: u32,
) -> Result<InstalledAndroidJre, String> {
    if major == 0 {
        let mut last_err = String::new();
        for candidate in [25, 21, 17] {
            match Box::pin(install_jre(runtimes_root, client, candidate)).await {
                Ok(installed) => return Ok(installed),
                Err(err) => last_err = err,
            }
        }
        return Err(format!(
            "Failed installing latest Android JRE fallback chain (25 -> 21 -> 17): {last_err}"
        ));
    }
    match major {
        8 => {
            install_split_jre(
                runtimes_root,
                client,
                8,
                JRE8_UNIVERSAL_URL,
                JRE8_BIN_ARM64_URL,
            )
            .await
        }
        17 => {
            install_split_jre(
                runtimes_root,
                client,
                17,
                JRE17_UNIVERSAL_URL,
                JRE17_BIN_ARM64_URL,
            )
            .await
        }
        21 => {
            install_split_jre(
                runtimes_root,
                client,
                21,
                JRE21_UNIVERSAL_URL,
                JRE21_BIN_ARM64_URL,
            )
            .await
        }
        25 => {
            install_split_jre(
                runtimes_root,
                client,
                25,
                JRE25_UNIVERSAL_URL,
                JRE25_BIN_ARM64_URL,
            )
            .await
        }
        other => Err(format!(
            "No built-in direct URL for Android JRE {other}. Supported: 8, 17, 21, 25 (or 0 for latest). Use 'Import' for custom builds."
        )),
    }
}

pub async fn install_mobileglues(
    runtimes_root: &Path,
    client: &DownloadClient,
) -> Result<InstalledRenderer, String> {
    let raw = client
        .get_text(MOBILEGLUES_LATEST_API)
        .await
        .map_err(|e| format!("Failed querying MobileGlues releases: {e}"))?;
    let val: serde_json::Value =
        serde_json::from_str(&raw).map_err(|e| format!("Invalid GitHub JSON: {e}"))?;
    let apk_url = val
        .get("assets")
        .and_then(|a| a.as_array())
        .and_then(|arr| {
            arr.iter().find_map(|item| {
                let name = item.get("name")?.as_str()?.to_ascii_lowercase();
                name.ends_with(".apk")
                    .then(|| item.get("browser_download_url")?.as_str().map(String::from))
                    .flatten()
            })
        })
        .ok_or_else(|| "MobileGlues release did not contain an APK asset".to_string())?;

    let base = android_runtimes_dir(runtimes_root).join("renderers");
    fs::create_dir_all(&base).map_err(|e| e.to_string())?;
    let tmp_apk = base.join(".download-mobileglues.apk");
    let dest_dir = base.join("mobileglues");
    client
        .download_file(&DownloadRequest::new(&apk_url, &tmp_apk))
        .await
        .map_err(|e| format!("Failed downloading MobileGlues APK: {e}"))?;

    if dest_dir.exists() {
        let _ = fs::remove_dir_all(&dest_dir);
    }
    let libs = extract_apk_arm64_libs(&tmp_apk, &dest_dir);
    let _ = fs::remove_file(&tmp_apk);
    let libs = libs?;
    let primary = libs
        .first()
        .ok_or_else(|| "MobileGlues APK contained no lib/arm64-v8a/*.so files".to_string())?;
    Ok(InstalledRenderer {
        name: "mobileglues".to_string(),
        lib_path: primary.to_string_lossy().into_owned(),
        lib_dir: dest_dir.to_string_lossy().into_owned(),
    })
}

pub fn import_runtime_archive(
    runtimes_root: &Path,
    kind: &str,
    archive_path: &Path,
    name: Option<&str>,
) -> Result<serde_json::Value, String> {
    if !archive_path.is_file() {
        return Err(format!(
            "Archive file does not exist: {}",
            archive_path.display()
        ));
    }
    let stem = archive_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("imported");
    let clean_name = sanitize_label(name.unwrap_or(stem), "imported");
    let base = android_runtimes_dir(runtimes_root);

    match kind.trim().to_ascii_lowercase().as_str() {
        "jre" => {
            let dest_dir = base.join("jre").join(&clean_name);
            if dest_dir.exists() {
                let _ = fs::remove_dir_all(&dest_dir);
            }
            extract_archive_safe(archive_path, &dest_dir)?;
            let info = find_jre_entry(&dest_dir, clean_name).ok_or_else(|| {
                let _ = fs::remove_dir_all(&dest_dir);
                "Imported JRE archive does not contain libjli.so".to_string()
            })?;
            serde_json::to_value(info).map_err(|e| e.to_string())
        }
        "renderer" => {
            let dest_dir = base.join("renderers").join(&clean_name);
            if dest_dir.exists() {
                let _ = fs::remove_dir_all(&dest_dir);
            }
            fs::create_dir_all(&dest_dir).map_err(|e| e.to_string())?;
            let ext = archive_path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if ext == "so" {
                let fname = archive_path
                    .file_name()
                    .ok_or_else(|| "Invalid renderer filename".to_string())?;
                let dst = dest_dir.join(fname);
                fs::copy(archive_path, &dst).map_err(|e| e.to_string())?;
                mark_executable_if_needed(&dst);
            } else if ext == "apk" {
                let libs = extract_apk_arm64_libs(archive_path, &dest_dir)?;
                if libs.is_empty() {
                    let _ = fs::remove_dir_all(&dest_dir);
                    return Err("APK contains no lib/arm64-v8a/*.so renderer library".to_string());
                }
            } else {
                extract_archive_safe(archive_path, &dest_dir)?;
            }
            let status = scan_runtimes(runtimes_root);
            let found = status
                .renderers
                .into_iter()
                .find(|r| r.name == clean_name)
                .ok_or_else(|| {
                    let _ = fs::remove_dir_all(&dest_dir);
                    "Imported renderer did not contain a .so library".to_string()
                })?;
            serde_json::to_value(found).map_err(|e| e.to_string())
        }
        "lwjgl" => {
            let lwjgl_dir = base.join("lwjgl");
            fs::create_dir_all(&lwjgl_dir).map_err(|e| e.to_string())?;
            let ext = archive_path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if ext == "jar" || ext == "so" {
                let fname = archive_path
                    .file_name()
                    .ok_or_else(|| "Invalid LWJGL filename".to_string())?;
                let dst = lwjgl_dir.join(fname);
                fs::copy(archive_path, &dst).map_err(|e| e.to_string())?;
                mark_executable_if_needed(&dst);
            } else {
                extract_archive_safe(archive_path, &lwjgl_dir)?;
            }
            Ok(json!(scan_runtimes(runtimes_root).lwjgl))
        }
        other => Err(format!("Unknown runtime import kind '{other}'")),
    }
}

pub fn patch_classpath_for_android(classpath: Vec<String>, lwjgl_jars: &[String]) -> Vec<String> {
    let mut out = Vec::with_capacity(lwjgl_jars.len() + classpath.len());
    out.extend(lwjgl_jars.iter().cloned());
    for entry in classpath {
        let low = entry.to_ascii_lowercase();
        let is_desktop_glfw = low.contains("lwjgl-glfw") && !low.contains("mcw-lwjgl-glfw");
        let is_desktop_native = low.contains("lwjgl")
            && (low.contains("natives-linux")
                || low.contains("natives-windows")
                || low.contains("natives-macos")
                || low.contains("natives-osx"));
        if !is_desktop_native && !is_desktop_glfw {
            out.push(entry);
        }
    }
    out
}

/// Clamps requested heap bounds to stay safely below the Android OOM killer ceiling.
pub fn clamp_android_memory_mb(min_mb: u32, max_mb: u32, total_mb: u32) -> (u32, u32) {
    let floor = 512u32;
    let ceiling = if total_mb > 0 {
        (total_mb.saturating_mul(3) / 4).max(floor)
    } else {
        8192
    };
    let clamped_max = max_mb.clamp(floor, ceiling);
    let clamped_min = min_mb.clamp(floor, clamped_max);
    (clamped_min, clamped_max)
}

pub fn ensure_android_jvm_defaults(jvm_args: &mut Vec<String>) {
    for flag in [
        "-Djava.awt.headless=true",
        "-Dorg.lwjgl.system.allocator=system",
    ] {
        let key = flag.split('=').next().unwrap_or(flag);
        let prefix = format!("{key}=");
        if !jvm_args.iter().any(|a| a.starts_with(&prefix)) {
            jvm_args.push(flag.to_string());
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MobileGluesConfig {
    pub enable_angle: i32,
    pub enable_no_error: i32,
    pub enable_ext_compute_shader: bool,
    pub enable_ext_timer_query: bool,
    pub enable_ext_direct_state_access: bool,
    pub max_glsl_cache_size: u32,
    pub custom_gl_version: i32,
    pub fsr1_setting: i32,
    pub angle_depth_clear_fix_mode: i32,
}

impl Default for MobileGluesConfig {
    fn default() -> Self {
        Self {
            enable_angle: 0,
            enable_no_error: 0,
            enable_ext_compute_shader: false,
            enable_ext_timer_query: true,
            enable_ext_direct_state_access: true,
            max_glsl_cache_size: 128,
            custom_gl_version: 0,
            fsr1_setting: 0,
            angle_depth_clear_fix_mode: 0,
        }
    }
}

pub fn load_mobileglues_config(renderer_dir: &Path) -> MobileGluesConfig {
    let path = renderer_dir.join("config.json");
    let Ok(raw) = fs::read_to_string(path) else {
        return MobileGluesConfig::default();
    };
    let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return MobileGluesConfig::default();
    };
    let d = MobileGluesConfig::default();
    let get_bool = |key: &str, fallback: bool| -> bool {
        match val.get(key) {
            Some(v) if v.is_i64() => v.as_i64().unwrap_or(0) > 0,
            Some(v) if v.is_u64() => v.as_u64().unwrap_or(0) > 0,
            Some(v) if v.is_boolean() => v.as_bool().unwrap_or(fallback),
            _ => fallback,
        }
    };
    let get_i32 = |key: &str, fallback: i32| -> i32 {
        val.get(key)
            .and_then(|v| v.as_i64())
            .map(|n| n as i32)
            .unwrap_or(fallback)
    };
    MobileGluesConfig {
        enable_angle: get_i32("enableANGLE", d.enable_angle),
        enable_no_error: get_i32("enableNoError", d.enable_no_error),
        enable_ext_compute_shader: get_bool("enableExtComputeShader", d.enable_ext_compute_shader),
        enable_ext_timer_query: get_bool("enableExtTimerQuery", d.enable_ext_timer_query),
        enable_ext_direct_state_access: get_bool(
            "enableExtDirectStateAccess",
            d.enable_ext_direct_state_access,
        ),
        max_glsl_cache_size: val
            .get("maxGlslCacheSize")
            .and_then(|v| v.as_u64())
            .map(|n| n as u32)
            .unwrap_or(d.max_glsl_cache_size),
        custom_gl_version: get_i32("customGLVersion", d.custom_gl_version),
        fsr1_setting: get_i32("fsr1Setting", d.fsr1_setting),
        angle_depth_clear_fix_mode: get_i32("angleDepthClearFixMode", d.angle_depth_clear_fix_mode),
    }
}

pub fn save_mobileglues_config(renderer_dir: &Path, cfg: &MobileGluesConfig) -> Result<(), String> {
    fs::create_dir_all(renderer_dir).map_err(|e| e.to_string())?;
    let path = renderer_dir.join("config.json");
    let mut map = fs::read_to_string(&path)
        .ok()
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();
    map.insert("enableANGLE".to_string(), json!(cfg.enable_angle));
    map.insert("enableNoError".to_string(), json!(cfg.enable_no_error));
    map.insert(
        "enableExtComputeShader".to_string(),
        json!(i32::from(cfg.enable_ext_compute_shader)),
    );
    map.insert(
        "enableExtTimerQuery".to_string(),
        json!(i32::from(cfg.enable_ext_timer_query)),
    );
    map.insert(
        "enableExtDirectStateAccess".to_string(),
        json!(i32::from(cfg.enable_ext_direct_state_access)),
    );
    map.insert(
        "maxGlslCacheSize".to_string(),
        json!(cfg.max_glsl_cache_size),
    );
    map.insert("customGLVersion".to_string(), json!(cfg.custom_gl_version));
    map.insert("fsr1Setting".to_string(), json!(cfg.fsr1_setting));
    map.insert(
        "angleDepthClearFixMode".to_string(),
        json!(cfg.angle_depth_clear_fix_mode),
    );
    let text =
        serde_json::to_string_pretty(&serde_json::Value::Object(map)).map_err(|e| e.to_string())?;
    fs::write(&path, text).map_err(|e| e.to_string())
}

pub fn ensure_mobileglues_config(renderer_dir: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(renderer_dir).map_err(|e| e.to_string())?;
    let path = renderer_dir.join("config.json");
    if !path.is_file() {
        save_mobileglues_config(renderer_dir, &MobileGluesConfig::default())?;
    }
    Ok(path)
}

pub fn is_mobileglues_dir(dir: &Path) -> bool {
    dir.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.to_ascii_lowercase().contains("mobileglues"))
}

pub fn build_android_launch_env(
    jre: Option<&InstalledAndroidJre>,
    renderer: Option<&InstalledRenderer>,
    lwjgl: &AndroidLwjglStatus,
    natives_dir: &str,
    game_dir: &str,
    tmp_dir: &str,
    app_native_lib_dir: Option<&str>,
) -> (Vec<(String, String)>, Vec<String>) {
    let mut env = vec![
        ("HOME".to_string(), game_dir.to_string()),
        ("TMPDIR".to_string(), tmp_dir.to_string()),
        ("LIBGL_ES".to_string(), "3".to_string()),
        ("LIBGL_MIPMAP".to_string(), "3".to_string()),
    ];
    let mut ld_dirs: Vec<String> = Vec::new();
    if let Some(j) = jre {
        env.push(("JAVA_HOME".to_string(), j.root_dir.clone()));
        ld_dirs.extend(j.lib_dirs.iter().cloned());
    }
    if let Some(r) = renderer {
        ld_dirs.push(r.lib_dir.clone());
        env.push(("MCW_RENDERER_LIB".to_string(), r.lib_path.clone()));
        if r.name.to_ascii_lowercase().contains("mobileglues") {
            env.push(("MG_DIR_PATH".to_string(), r.lib_dir.clone()));
        }
    }
    if let Some(app_libs) = app_native_lib_dir.filter(|s| !s.is_empty()) {
        ld_dirs.push(app_libs.to_string());
    }
    if lwjgl.installed || !lwjgl.native_dir.is_empty() {
        ld_dirs.push(lwjgl.native_dir.clone());
    }
    if !natives_dir.is_empty() {
        ld_dirs.push(natives_dir.to_string());
    }
    if !ld_dirs.is_empty() {
        env.push(("LD_LIBRARY_PATH".to_string(), ld_dirs.join(":")));
    }

    let mut extra_jvm = vec![
        "-Dos.name=Linux".to_string(),
        format!("-Duser.home={game_dir}"),
        format!("-Djava.io.tmpdir={tmp_dir}"),
        format!("-Dorg.lwjgl.system.SharedLibraryExtractPath={tmp_dir}"),
        format!("-Djna.tmpdir={tmp_dir}"),
    ];
    ensure_android_jvm_defaults(&mut extra_jvm);
    if jre.is_some_and(|j| j.major >= 21) {
        extra_jvm.push("--enable-native-access=ALL-UNNAMED".to_string());
    }
    if let Some(app_libs) = app_native_lib_dir.filter(|s| !s.is_empty()) {
        extra_jvm.push(format!("-Dmcw.native.dir={app_libs}"));
        extra_jvm.push(format!("-Djna.boot.library.path={app_libs}"));
        extra_jvm.push("-Djna.nosys=false".to_string());
        extra_jvm.push("-Djna.nounpack=true".to_string());
    }
    if let Some(r) = renderer {
        if !r.lib_path.is_empty() {
            extra_jvm.push(format!("-Dorg.lwjgl.opengl.libname={}", r.lib_path));
        }
    }
    let mut lib_search: Vec<&str> = Vec::new();
    if let Some(r) = renderer {
        if !r.lib_dir.is_empty() {
            lib_search.push(&r.lib_dir);
        }
    }
    if let Some(app_libs) = app_native_lib_dir.filter(|s| !s.is_empty()) {
        lib_search.push(app_libs);
    }
    if lwjgl.installed && !lwjgl.native_dir.is_empty() {
        lib_search.push(&lwjgl.native_dir);
    }
    if !natives_dir.is_empty() {
        lib_search.push(natives_dir);
    }
    if !lib_search.is_empty() {
        let joined = lib_search.join(":");
        extra_jvm.push(format!("-Dorg.lwjgl.librarypath={joined}"));
        extra_jvm.push(format!("-Djava.library.path={joined}"));
    }
    (env, extra_jvm)
}

fn fabric_mod_id_is_incompatible(jar_path: &Path) -> bool {
    let Ok(file) = File::open(jar_path) else {
        return false;
    };
    let Ok(mut zip) = ZipArchive::new(BufReader::new(file)) else {
        return false;
    };
    let Ok(entry) = zip.by_name("fabric.mod.json") else {
        return false;
    };
    let Ok(val) = serde_json::from_reader::<_, serde_json::Value>(entry) else {
        return false;
    };
    val.get("id")
        .and_then(|v| v.as_str())
        .is_some_and(|id| id.trim().eq_ignore_ascii_case("ixeris"))
}

/// Disables known desktop-only mods that crash Android GLFW bridges (e.g. Ixeris),
/// matching either filename stem or `fabric.mod.json` `"id"`.
pub fn disable_android_incompatible_mods(mods_dir: &Path) -> Vec<String> {
    if !mods_dir.is_dir() {
        return Vec::new();
    }
    let Ok(entries) = fs::read_dir(mods_dir) else {
        return Vec::new();
    };
    let mut disabled = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let lower = file_name.to_ascii_lowercase();
        let Some(stem) = lower.strip_suffix(".jar") else {
            continue;
        };
        let incompatible = stem == "ixeris"
            || stem.starts_with("ixeris-")
            || stem.starts_with("ixeris_")
            || fabric_mod_id_is_incompatible(&path);
        if !incompatible {
            continue;
        }
        let dest = mods_dir.join(format!("{file_name}.disabled"));
        if dest.exists() {
            let _ = fs::remove_file(&dest);
        }
        if fs::rename(&path, &dest).is_ok() {
            disabled.push(file_name.to_string());
        }
    }
    disabled.sort();
    disabled
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::tempdir;
    use zip::write::SimpleFileOptions;
    use zip::ZipWriter;

    fn make_zip(path: &Path, entries: &[(&str, &[u8])]) {
        let mut zw = ZipWriter::new(File::create(path).unwrap());
        let opts = SimpleFileOptions::default();
        for (name, data) in entries {
            zw.start_file(*name, opts).unwrap();
            zw.write_all(data).unwrap();
        }
        zw.finish().unwrap();
    }

    #[test]
    fn scans_jre8_and_jre17_android_layouts() {
        let dir = tempdir().unwrap();
        let jre8 = android_runtimes_dir(dir.path()).join("jre/jre-8/lib/aarch64/jli");
        let jre17 = android_runtimes_dir(dir.path()).join("jre/jre-17/lib/jli");
        fs::create_dir_all(&jre8).unwrap();
        fs::create_dir_all(&jre17).unwrap();
        fs::write(jre8.join("libjli.so"), b"elf").unwrap();
        fs::write(jre17.join("libjli.so"), b"elf").unwrap();
        fs::write(
            android_runtimes_dir(dir.path()).join("jre/jre-17/release"),
            "JAVA_VERSION=\"17.0.12\"\n",
        )
        .unwrap();

        let status = scan_runtimes(dir.path());
        assert_eq!(status.jres.len(), 2);
        assert_eq!(status.jres[0].major, 8);
        assert_eq!(status.jres[1].major, 17);
    }

    #[test]
    fn extracts_only_arm64_libs_from_apk() {
        let dir = tempdir().unwrap();
        let apk = dir.path().join("MobileGlues.apk");
        make_zip(
            &apk,
            &[
                ("lib/arm64-v8a/libmobileglues.so", b"arm64-so"),
                ("lib/armeabi-v7a/libmobileglues.so", b"arm32-so"),
                ("classes.dex", b"dex"),
            ],
        );
        let out = dir.path().join("out");
        let extracted = extract_apk_arm64_libs(&apk, &out).unwrap();
        assert_eq!(extracted.len(), 1);
        assert_eq!(
            fs::read(out.join("libmobileglues.so")).unwrap(),
            b"arm64-so"
        );
    }

    #[test]
    fn rejects_zip_traversal() {
        let dir = tempdir().unwrap();
        let bad = dir.path().join("bad.zip");
        make_zip(&bad, &[("../evil.so", b"bad")]);
        assert!(extract_archive_safe(&bad, &dir.path().join("dest")).is_err());
    }

    #[test]
    fn patches_classpath_replacing_desktop_lwjgl_natives() {
        let patched = patch_classpath_for_android(
            vec![
                "/libs/lwjgl-3.3.3.jar".into(),
                "/libs/lwjgl-3.3.3-natives-linux.jar".into(),
                "/libs/lwjgl-glfw-3.3.3-natives-windows.jar".into(),
                "/libs/client.jar".into(),
            ],
            &["/android/lwjgl/lwjgl-android.jar".into()],
        );
        assert_eq!(
            patched,
            vec![
                "/android/lwjgl/lwjgl-android.jar",
                "/libs/lwjgl-3.3.3.jar",
                "/libs/client.jar",
            ]
        );
    }

    #[test]
    fn selects_exact_jre_or_falls_back_to_latest_25() {
        let mk = |major: u32| InstalledAndroidJre {
            name: format!("jre-{major}"),
            major,
            root_dir: format!("/rt/jre-{major}"),
            libjli_path: format!("/rt/jre-{major}/lib/jli/libjli.so"),
            lib_dirs: vec![],
        };
        let jres = vec![mk(8), mk(17), mk(25)];
        assert_eq!(
            select_best_jre_with_fallback(&jres, 17, false)
                .unwrap()
                .major,
            17
        );
        assert_eq!(
            select_best_jre_with_fallback(&jres, 21, false)
                .unwrap()
                .major,
            25
        );
        assert_eq!(
            select_best_jre_with_fallback(&jres, 17, true)
                .unwrap()
                .major,
            25
        );
    }

    #[test]
    fn strips_desktop_lwjgl_glfw_and_natives_from_classpath() {
        let patched = patch_classpath_for_android(
            vec![
                "/libs/lwjgl-glfw-3.3.3.jar".into(),
                "/libs/lwjgl-glfw-3.3.3-natives-linux.jar".into(),
                "/libs/lwjgl-opengl-3.3.3.jar".into(),
                "/libs/client.jar".into(),
            ],
            &["/android/lwjgl/mcw-lwjgl-glfw.jar".into()],
        );
        assert_eq!(
            patched,
            vec![
                "/android/lwjgl/mcw-lwjgl-glfw.jar",
                "/libs/lwjgl-opengl-3.3.3.jar",
                "/libs/client.jar",
            ]
        );
    }

    #[test]
    fn detects_bundled_lwjgl_natives_in_app_native_lib_dir() {
        let dir = tempdir().unwrap();
        let lwjgl_dir = android_runtimes_dir(dir.path()).join("lwjgl");
        let app_libs = dir.path().join("native_libs");
        fs::create_dir_all(&lwjgl_dir).unwrap();
        fs::create_dir_all(&app_libs).unwrap();
        fs::write(lwjgl_dir.join("mcw-lwjgl-glfw.jar"), b"jar").unwrap();
        assert!(
            !scan_runtimes_with_native_dir(dir.path(), Some(&app_libs))
                .lwjgl
                .installed
        );
        fs::write(app_libs.join("liblwjgl.so"), b"elf").unwrap();
        assert!(
            scan_runtimes_with_native_dir(dir.path(), Some(&app_libs))
                .lwjgl
                .installed
        );
    }

    #[test]
    fn allows_in_bounds_relative_symlink_in_tar() {
        let dir = tempdir().unwrap();
        let mut buf = Vec::new();
        {
            let mut builder = tar::Builder::new(&mut buf);
            let license = b"GPLv2+CE";
            let mut file_hdr = tar::Header::new_gnu();
            file_hdr.set_size(license.len() as u64);
            file_hdr.set_mode(0o644);
            file_hdr.set_cksum();
            builder
                .append_data(
                    &mut file_hdr,
                    "legal/java.base/ADDITIONAL_LICENSE_INFO",
                    &license[..],
                )
                .unwrap();

            let mut link_hdr = tar::Header::new_gnu();
            link_hdr.set_entry_type(tar::EntryType::Symlink);
            link_hdr.set_size(0);
            link_hdr.set_mode(0o777);
            link_hdr.set_cksum();
            builder
                .append_link(
                    &mut link_hdr,
                    "legal/java.compiler/ADDITIONAL_LICENSE_INFO",
                    "../java.base/ADDITIONAL_LICENSE_INFO",
                )
                .unwrap();
            builder.finish().unwrap();
        }
        extract_tar_reader(&buf[..], dir.path()).unwrap();
        assert!(dir
            .path()
            .join("legal/java.base/ADDITIONAL_LICENSE_INFO")
            .is_file());
    }

    #[test]
    fn rejects_escaping_symlink_in_tar() {
        let dir = tempdir().unwrap();
        let mut buf = Vec::new();
        {
            let mut builder = tar::Builder::new(&mut buf);
            let mut link_hdr = tar::Header::new_gnu();
            link_hdr.set_entry_type(tar::EntryType::Symlink);
            link_hdr.set_size(0);
            link_hdr.set_mode(0o777);
            link_hdr.set_cksum();
            builder
                .append_link(&mut link_hdr, "legal/evil", "../../outside")
                .unwrap();
            builder.finish().unwrap();
        }
        assert!(extract_tar_reader(&buf[..], dir.path()).is_err());
    }

    #[test]
    fn detects_flat_lib_libjli_layout_for_jre_17_21_25() {
        let dir = tempdir().unwrap();
        let jre25 = android_runtimes_dir(dir.path()).join("jre").join("jre-25");
        fs::create_dir_all(jre25.join("lib").join("server")).unwrap();
        fs::write(jre25.join("release"), "JAVA_VERSION=\"25.0.1\"\n").unwrap();
        fs::write(jre25.join("lib").join("libjli.so"), b"elf").unwrap();
        fs::write(jre25.join("lib").join("server").join("libjvm.so"), b"elf").unwrap();

        let status = scan_runtimes(dir.path());
        assert_eq!(status.jres.len(), 1);
        assert_eq!(status.jres[0].major, 25);
        assert!(status.jres[0]
            .libjli_path
            .replace('\\', "/")
            .ends_with("lib/libjli.so"));
    }

    #[test]
    fn orders_ld_library_path_with_server_before_lib_for_openjdk() {
        let dir = tempdir().unwrap();
        let jre25 = android_runtimes_dir(dir.path()).join("jre").join("jre-25");
        fs::create_dir_all(jre25.join("lib").join("server")).unwrap();
        fs::write(jre25.join("release"), "JAVA_VERSION=\"25.0.1\"\n").unwrap();
        fs::write(jre25.join("lib").join("libjli.so"), b"elf").unwrap();
        fs::write(jre25.join("lib").join("server").join("libjvm.so"), b"elf").unwrap();

        let renderer = InstalledRenderer {
            name: "mobileglues".to_string(),
            lib_path: "/rt/renderers/mobileglues/libmobileglues.so".to_string(),
            lib_dir: "/rt/renderers/mobileglues".to_string(),
        };
        let status = scan_runtimes(dir.path());
        let (env, extra_jvm) = build_android_launch_env(
            Some(&status.jres[0]),
            Some(&renderer),
            &status.lwjgl,
            "/natives",
            "/game",
            "/tmp",
            Some("/app/lib/arm64"),
        );
        assert!(extra_jvm.contains(&"--enable-native-access=ALL-UNNAMED".to_string()));
        assert!(extra_jvm.contains(&"-Dmcw.native.dir=/app/lib/arm64".to_string()));
        assert!(extra_jvm.contains(&"-Djna.boot.library.path=/app/lib/arm64".to_string()));
        assert!(extra_jvm.contains(&"-Djna.nosys=false".to_string()));
        assert!(extra_jvm.contains(&"-Djna.nounpack=true".to_string()));
        assert!(extra_jvm.contains(&format!("-Dorg.lwjgl.opengl.libname={}", renderer.lib_path)));
        let lwjgl_lib_path = extra_jvm
            .iter()
            .find_map(|a| a.strip_prefix("-Dorg.lwjgl.librarypath="))
            .unwrap();
        assert!(
            lwjgl_lib_path.split(':').any(|p| p == renderer.lib_dir),
            "org.lwjgl.librarypath '{lwjgl_lib_path}' missing '{}'",
            renderer.lib_dir
        );
        let ld = env
            .iter()
            .find(|(k, _)| k == "LD_LIBRARY_PATH")
            .map(|(_, v)| v.as_str())
            .unwrap();
        let expected_prefix = format!(
            "{}:{}",
            jre25.join("lib").join("server").to_string_lossy(),
            jre25.join("lib").to_string_lossy()
        );
        assert!(
            ld == expected_prefix || ld.starts_with(&format!("{expected_prefix}:")),
            "LD_LIBRARY_PATH '{ld}' did not start with '{expected_prefix}'"
        );
    }

    #[test]
    fn disables_known_android_incompatible_mods_and_sets_headless_awt() {
        let dir = tempdir().unwrap();
        let mods_dir = dir.path().join("mods");
        fs::create_dir_all(&mods_dir).unwrap();
        fs::write(mods_dir.join("ixeris-4.6.5+1.21.11-fabric.jar"), b"stub").unwrap();
        make_zip(
            &mods_dir.join("renamed-poll-mod.jar"),
            &[("fabric.mod.json", br#"{"schemaVersion":1,"id":"ixeris"}"#)],
        );
        fs::write(mods_dir.join("sodium-0.8.12+mc1.21.11.jar"), b"stub").unwrap();
        fs::write(mods_dir.join("lithium.jar"), b"stub").unwrap();

        let disabled = disable_android_incompatible_mods(&mods_dir);
        assert_eq!(
            disabled,
            vec!["ixeris-4.6.5+1.21.11-fabric.jar", "renamed-poll-mod.jar"]
        );
        assert!(mods_dir
            .join("ixeris-4.6.5+1.21.11-fabric.jar.disabled")
            .is_file());
        assert!(mods_dir.join("renamed-poll-mod.jar.disabled").is_file());
        assert!(!mods_dir.join("ixeris-4.6.5+1.21.11-fabric.jar").exists());
        assert!(!mods_dir.join("renamed-poll-mod.jar").exists());
        assert!(mods_dir.join("sodium-0.8.12+mc1.21.11.jar").is_file());
        assert!(mods_dir.join("lithium.jar").is_file());

        let status = scan_runtimes(dir.path());
        let (_, extra_jvm) =
            build_android_launch_env(None, None, &status.lwjgl, "/n", "/g", "/t", None);
        assert!(extra_jvm.contains(&"-Djava.awt.headless=true".to_string()));
        assert!(extra_jvm.contains(&"-Dorg.lwjgl.system.allocator=system".to_string()));

        let mut args = vec!["-Xmx2048M".to_string()];
        ensure_android_jvm_defaults(&mut args);
        ensure_android_jvm_defaults(&mut args);
        assert_eq!(
            args.iter()
                .filter(|a| a.starts_with("-Djava.awt.headless="))
                .count(),
            1
        );
        assert_eq!(
            args.iter()
                .filter(|a| a.starts_with("-Dorg.lwjgl.system.allocator="))
                .count(),
            1
        );
    }

    #[test]
    fn creates_preserves_and_roundtrips_mobileglues_config() {
        let dir = tempdir().unwrap();
        let mg_dir = dir.path().join("mobileglues");
        let cfg_path = ensure_mobileglues_config(&mg_dir).unwrap();
        assert!(cfg_path.is_file());

        let raw: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&cfg_path).unwrap()).unwrap();
        assert_eq!(raw["enableExtDirectStateAccess"], 1);
        assert_eq!(raw["enableExtTimerQuery"], 1);
        assert_eq!(raw["enableExtComputeShader"], 0);
        assert_eq!(raw["maxGlslCacheSize"], 128);

        let mut cfg = load_mobileglues_config(&mg_dir);
        cfg.enable_ext_compute_shader = true;
        cfg.max_glsl_cache_size = 256;
        cfg.custom_gl_version = 43;
        cfg.enable_no_error = 2;
        save_mobileglues_config(&mg_dir, &cfg).unwrap();

        let mut raw_custom: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&cfg_path).unwrap()).unwrap();
        raw_custom["customUnknownKey"] = serde_json::json!("keep-me");
        fs::write(&cfg_path, serde_json::to_string(&raw_custom).unwrap()).unwrap();

        // ensure_mobileglues_config must not overwrite an existing user config.
        ensure_mobileglues_config(&mg_dir).unwrap();
        let reloaded = load_mobileglues_config(&mg_dir);
        assert_eq!(reloaded, cfg);

        save_mobileglues_config(&mg_dir, &reloaded).unwrap();
        let after_save: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&cfg_path).unwrap()).unwrap();
        assert_eq!(after_save["customUnknownKey"], "keep-me");
    }

    #[test]
    fn clamps_android_memory_within_safe_bounds() {
        let (min_mb, max_mb) = clamp_android_memory_mb(2048, 8192, 6000);
        assert_eq!(max_mb, 4500);
        assert!(min_mb <= max_mb);
        assert_eq!(clamp_android_memory_mb(1024, 512, 8000), (512, 512));
        assert_eq!(clamp_android_memory_mb(128, 256, 4000), (512, 512));
        assert_eq!(clamp_android_memory_mb(1024, 2048, 0), (1024, 2048));
    }
}
