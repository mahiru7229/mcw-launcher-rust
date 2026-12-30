use crate::java_diagnostics::JavaRecoveryDiagnostics;
use crate::{Result, RuntimeError};
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, OnceLock};
use std::time::UNIX_EPOCH;

pub struct JavaMajorPolicy;

impl JavaMajorPolicy {
    pub const SUPPORTED_MAJORS: [u32; 4] = [8, 17, 21, 25];

    pub fn required_for_minecraft(game_version: &str, metadata_major: Option<u32>) -> Result<u32> {
        if let Some(major) = metadata_major {
            if major < 1 {
                return Err(RuntimeError::InvalidJavaMajor(major.to_string()));
            }
            return Ok(major);
        }

        let trimmed = game_version.trim();
        static MC_VER_RE: OnceLock<Regex> = OnceLock::new();
        let re = MC_VER_RE.get_or_init(|| Regex::new(r"^(\d+)\.(\d+)(?:\.(\d+))?$").unwrap());
        let Some(caps) = re.captures(trimmed) else {
            return Ok(8);
        };
        let major: u32 = caps.get(1).unwrap().as_str().parse().unwrap_or(0);
        let minor: u32 = caps.get(2).unwrap().as_str().parse().unwrap_or(0);
        let patch: u32 = caps
            .get(3)
            .and_then(|m| m.as_str().parse().ok())
            .unwrap_or(0);

        if major >= 26 {
            Ok(25)
        } else if major == 1 {
            if minor <= 16 {
                Ok(8)
            } else if minor == 17 {
                Ok(16)
            } else if minor < 20 || (minor == 20 && patch <= 4) {
                Ok(17)
            } else {
                Ok(21)
            }
        } else {
            Ok(8)
        }
    }

    pub fn resolve(required_major: u32) -> Result<u32> {
        for managed in Self::SUPPORTED_MAJORS {
            if required_major <= managed {
                return Ok(managed);
            }
        }
        Err(RuntimeError::UnsupportedJavaMajor(required_major))
    }

    pub fn accepted_majors(required_major: u32, allow_higher: bool) -> Result<Vec<u32>> {
        let managed = Self::resolve(required_major)?;
        let mut majors = vec![required_major];
        if managed != required_major {
            majors.push(managed);
        }
        if allow_higher {
            for m in Self::SUPPORTED_MAJORS {
                if m >= required_major && !majors.contains(&m) {
                    majors.push(m);
                }
            }
        }
        Ok(majors)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JavaInstallation {
    pub path: PathBuf,
    pub major: u32,
    pub version_string: String,
}

pub struct JavaDiscovery;

type ProbeCacheEntry = (u64, u128, u32, String);

fn java_probe_cache() -> &'static Mutex<HashMap<PathBuf, ProbeCacheEntry>> {
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, ProbeCacheEntry>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(crate) fn jdk_root_dir(executable: &Path) -> PathBuf {
    match executable.parent() {
        Some(parent)
            if parent
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|s| s.eq_ignore_ascii_case("bin")) =>
        {
            parent.parent().unwrap_or(parent).to_path_buf()
        }
        Some(parent) => parent.to_path_buf(),
        None => executable.to_path_buf(),
    }
}

pub(crate) fn parse_release_file_map(jdk_root: &Path) -> Option<HashMap<String, String>> {
    let raw = std::fs::read_to_string(jdk_root.join("release")).ok()?;
    let mut map = HashMap::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            let key = k.trim();
            let val = v.trim().trim_matches('"').trim_matches('\'');
            if !key.is_empty() && !val.is_empty() {
                map.insert(key.to_string(), val.to_string());
            }
        }
    }
    (!map.is_empty()).then_some(map)
}

fn probe_from_release_file(java_exe: &Path) -> Option<(u32, String)> {
    let jdk_root = jdk_root_dir(java_exe);
    let map = parse_release_file_map(&jdk_root)?;
    let version_string = map.get("JAVA_VERSION")?.clone();
    let major = parse_major_from_version_string(&version_string)?;
    Some((major, version_string))
}

impl JavaDiscovery {
    pub fn discover(runtimes_root: Option<&Path>) -> Vec<JavaInstallation> {
        let mut candidates: Vec<PathBuf> = Vec::new();
        let exe_name = if cfg!(windows) { "java.exe" } else { "java" };

        // 1. Managed runtimes folder
        if let Some(root) = runtimes_root {
            Self::scan_jdk_parent(root, exe_name, &mut candidates);
        }

        // 2. JAVA_HOME
        if let Ok(java_home) = env::var("JAVA_HOME") {
            let p = PathBuf::from(java_home).join("bin").join(exe_name);
            candidates.push(p);
        }

        // 3. PATH
        if let Ok(path_var) = env::var("PATH") {
            for dir in env::split_paths(&path_var) {
                let p = dir.join(exe_name);
                if p.is_file() {
                    candidates.push(p);
                }
            }
        }

        // 4. Standard OS install locations
        #[cfg(windows)]
        {
            for root in [
                r"C:\Program Files\Eclipse Adoptium",
                r"C:\Program Files\Java",
                r"C:\Program Files\Microsoft",
                r"C:\Program Files\Zulu",
                r"C:\Program Files\BellSoft",
                r"C:\Program Files\Amazon Corretto",
            ] {
                Self::scan_jdk_parent(Path::new(root), exe_name, &mut candidates);
            }
        }
        #[cfg(target_os = "macos")]
        {
            Self::scan_jdk_parent(
                Path::new("/Library/Java/JavaVirtualMachines"),
                exe_name,
                &mut candidates,
            );
            if let Ok(home) = env::var("HOME") {
                Self::scan_jdk_parent(
                    &PathBuf::from(home)
                        .join("Library")
                        .join("Java")
                        .join("JavaVirtualMachines"),
                    exe_name,
                    &mut candidates,
                );
            }
            for root in ["/opt/homebrew/opt", "/usr/local/opt"] {
                Self::scan_jdk_parent(Path::new(root), exe_name, &mut candidates);
            }
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            for root in ["/usr/lib/jvm", "/usr/java", "/opt/java"] {
                Self::scan_jdk_parent(Path::new(root), exe_name, &mut candidates);
            }
        }

        Self::collect_and_probe(candidates)
    }

    pub fn discover_in_dir(root: &Path) -> Vec<JavaInstallation> {
        let mut candidates = Vec::new();
        let exe_name = if cfg!(windows) { "java.exe" } else { "java" };
        Self::scan_jdk_parent(root, exe_name, &mut candidates);
        Self::collect_and_probe(candidates)
    }

    fn collect_and_probe(candidates: Vec<PathBuf>) -> Vec<JavaInstallation> {
        let mut seen = HashSet::new();
        let mut found = Vec::new();

        for cand in candidates {
            if !cand.is_file() {
                continue;
            }
            let canonical = strip_verbatim_prefix(std::fs::canonicalize(&cand).unwrap_or(cand));
            if !seen.insert(canonical.clone()) {
                continue;
            }
            if let Some(info) = Self::probe(&canonical) {
                found.push(info);
            }
        }

        found.sort_by_key(|j| (j.major, j.path.clone()));
        found
    }

    fn scan_jdk_parent(parent: &Path, exe_name: &str, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(parent) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let candidates = [
                    path.join("bin").join(exe_name),
                    path.join("Contents")
                        .join("Home")
                        .join("bin")
                        .join(exe_name),
                    path.join("libexec")
                        .join("openjdk.jdk")
                        .join("Contents")
                        .join("Home")
                        .join("bin")
                        .join(exe_name),
                ];
                for cand in candidates {
                    if cand.is_file() {
                        out.push(cand);
                    }
                }
            }
        }
    }

    pub fn probe(java_exe: &Path) -> Option<JavaInstallation> {
        let meta = std::fs::metadata(java_exe).ok()?;
        if !meta.is_file() {
            return None;
        }
        let file_len = meta.len();
        let mtime_ns = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let cache_key = strip_verbatim_prefix(
            std::fs::canonicalize(java_exe).unwrap_or_else(|_| java_exe.to_path_buf()),
        );

        if mtime_ns > 0 {
            if let Ok(guard) = java_probe_cache().lock() {
                if let Some((c_len, c_mtime, major, version_string)) = guard.get(&cache_key) {
                    if *c_len == file_len && *c_mtime == mtime_ns {
                        return Some(JavaInstallation {
                            path: java_exe.to_path_buf(),
                            major: *major,
                            version_string: version_string.clone(),
                        });
                    }
                }
            }
        }

        let (major, version_string) = if let Some(parsed) = probe_from_release_file(java_exe) {
            parsed
        } else {
            let mut cmd = Command::new(java_exe);
            cmd.arg("-version");
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            let output = cmd.output().ok()?;
            let combined = format!(
                "{}\n{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            parse_java_version_output(&combined)?
        };

        if mtime_ns > 0 {
            if let Ok(mut guard) = java_probe_cache().lock() {
                guard.insert(
                    cache_key,
                    (file_len, mtime_ns, major, version_string.clone()),
                );
            }
        }

        Some(JavaInstallation {
            path: java_exe.to_path_buf(),
            major,
            version_string,
        })
    }
}

/// On Windows, resolves `java.exe` to sibling `javaw.exe` when present so GUI launches
/// (Minecraft, OptiFine installer) never open a black console window.
pub fn prefer_javaw_on_windows(java_exe: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(name) = java_exe.file_name().and_then(|n| n.to_str()) {
            if name.eq_ignore_ascii_case("java.exe") {
                let javaw = java_exe.with_file_name("javaw.exe");
                if javaw.is_file() {
                    return javaw;
                }
            }
        }
    }
    java_exe.to_path_buf()
}

pub fn parse_java_version_output(output: &str) -> Option<(u32, String)> {
    static VER_RE: OnceLock<Regex> = OnceLock::new();
    let re = VER_RE.get_or_init(|| Regex::new(r#"version\s+"([^"]+)""#).unwrap());
    let version_str = re.captures(output)?.get(1)?.as_str().to_string();
    let major = parse_major_from_version_string(&version_str)?;
    Some((major, version_str))
}

fn strip_verbatim_prefix(path: PathBuf) -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(s) = path.to_str() {
            if let Some(stripped) = s.strip_prefix(r"\\?\") {
                return PathBuf::from(stripped);
            }
        }
    }
    path
}

fn parse_major_from_version_string(version: &str) -> Option<u32> {
    let mut parts = version.split(['.', '_', '-', '+']);
    let first: u32 = parts.next()?.parse().ok()?;
    if first == 1 {
        parts.next()?.parse().ok()
    } else {
        Some(first)
    }
}

pub struct JavaResolver;

impl JavaResolver {
    pub fn resolve(
        required_major: u32,
        preferred_path: Option<&Path>,
        runtimes_root: Option<&Path>,
        allow_higher: bool,
    ) -> Result<JavaInstallation> {
        let managed = JavaMajorPolicy::resolve(required_major)?;

        if let Some(preferred) = preferred_path {
            if !preferred.is_file() {
                return Err(RuntimeError::InvalidJavaPath {
                    path: preferred.display().to_string(),
                    reason: "file does not exist".to_string(),
                });
            }
            let info =
                JavaDiscovery::probe(preferred).ok_or_else(|| RuntimeError::InvalidJavaPath {
                    path: preferred.display().to_string(),
                    reason: "could not determine Java version".to_string(),
                })?;
            if info.major < required_major {
                JavaRecoveryDiagnostics::record(
                    "java.resolve.rejected_preferred",
                    format!(
                        "{} (Java {} < required {})",
                        preferred.display(),
                        info.major,
                        required_major
                    ),
                );
                return Err(RuntimeError::InvalidJavaPath {
                    path: preferred.display().to_string(),
                    reason: format!(
                        "Java {} is too old (requires Java {}+)",
                        info.major, required_major
                    ),
                });
            }
            JavaRecoveryDiagnostics::record(
                "java.resolve.preferred",
                format!("Java {} at {}", info.major, info.path.display()),
            );
            return Ok(info);
        }

        let accepted = JavaMajorPolicy::accepted_majors(required_major, allow_higher)?;

        if let Some(root) = runtimes_root {
            let managed_found = JavaDiscovery::discover_in_dir(root);
            if let Some(found) =
                pick_matching_installation(&managed_found, required_major, &accepted, allow_higher)
            {
                return Ok(found);
            }
        }

        let discovered = JavaDiscovery::discover(runtimes_root);
        if let Some(found) =
            pick_matching_installation(&discovered, required_major, &accepted, allow_higher)
        {
            return Ok(found);
        }

        JavaRecoveryDiagnostics::record(
            "java.resolve.missing",
            format!("No compatible Java >= {required_major} (managed target {managed})"),
        );
        Err(RuntimeError::NoCompatibleJava {
            required: required_major,
            managed,
        })
    }
}

fn pick_matching_installation(
    discovered: &[JavaInstallation],
    required_major: u32,
    accepted: &[u32],
    allow_higher: bool,
) -> Option<JavaInstallation> {
    // 1. Prefer exact match in accepted order (required, managed, then higher).
    for target_major in accepted {
        if let Some(found) = discovered.iter().find(|j| j.major == *target_major) {
            JavaRecoveryDiagnostics::record(
                "java.resolve.discovered",
                format!(
                    "Selected Java {} (required {}+) at {}",
                    found.major,
                    required_major,
                    found.path.display()
                ),
            );
            return Some(found.clone());
        }
    }

    // 2. If allow_higher, also accept any installed Java >= required_major (e.g. Java 22/23/24/25).
    if allow_higher {
        if let Some(found) = discovered.iter().find(|j| j.major >= required_major) {
            JavaRecoveryDiagnostics::record(
                "java.resolve.higher",
                format!(
                    "Selected higher Java {} (required {}+) at {}",
                    found.major,
                    required_major,
                    found.path.display()
                ),
            );
            return Some(found.clone());
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_legacy_and_modern_java_version_strings() {
        assert_eq!(
            parse_java_version_output(r#"java version "1.8.0_412""#),
            Some((8, "1.8.0_412".to_string()))
        );
        assert_eq!(
            parse_java_version_output(r#"openjdk version "17.0.12" 2024-07-16"#),
            Some((17, "17.0.12".to_string()))
        );
        assert_eq!(
            parse_java_version_output(r#"openjdk version "21.0.5" 2024-10-15 LTS"#),
            Some((21, "21.0.5".to_string()))
        );
        assert_eq!(
            parse_java_version_output(r#"openjdk version "25.0.4" 2026-07-21 LTS"#),
            Some((25, "25.0.4".to_string()))
        );
    }

    #[test]
    fn java_major_policy_matches_minecraft_versions() {
        assert_eq!(
            JavaMajorPolicy::required_for_minecraft("1.16.5", None).unwrap(),
            8
        );
        assert_eq!(
            JavaMajorPolicy::required_for_minecraft("1.17.1", None).unwrap(),
            16
        );
        assert_eq!(
            JavaMajorPolicy::required_for_minecraft("1.20.4", None).unwrap(),
            17
        );
        assert_eq!(
            JavaMajorPolicy::required_for_minecraft("1.21.4", None).unwrap(),
            21
        );
        assert_eq!(
            JavaMajorPolicy::required_for_minecraft("1.21.4", Some(21)).unwrap(),
            21
        );
        assert_eq!(
            JavaMajorPolicy::required_for_minecraft("26.1", None).unwrap(),
            25
        );
        assert_eq!(
            JavaMajorPolicy::required_for_minecraft("26.4.1", None).unwrap(),
            25
        );
        assert_eq!(
            JavaMajorPolicy::required_for_minecraft("26.4.1", Some(25)).unwrap(),
            25
        );
    }

    #[test]
    fn prefer_javaw_selects_sibling_javaw_when_present() {
        let dir = std::env::temp_dir().join(format!("mcw_javaw_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let java_exe = dir.join("java.exe");
        let javaw_exe = dir.join("javaw.exe");
        std::fs::write(&java_exe, b"").unwrap();

        // Without javaw.exe, falls back to java.exe
        assert_eq!(prefer_javaw_on_windows(&java_exe), java_exe);

        // With javaw.exe present, Windows switches to javaw.exe
        std::fs::write(&javaw_exe, b"").unwrap();
        #[cfg(target_os = "windows")]
        assert_eq!(prefer_javaw_on_windows(&java_exe), javaw_exe);
        #[cfg(not(target_os = "windows"))]
        assert_eq!(prefer_javaw_on_windows(&java_exe), java_exe);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn probe_reads_jdk_release_file_without_spawning_jvm() {
        let dir =
            std::env::temp_dir().join(format!("mcw_java_release_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let bin_dir = dir.join("bin");
        std::fs::create_dir_all(&bin_dir).unwrap();
        let exe_name = if cfg!(windows) { "java.exe" } else { "java" };
        let java_exe = bin_dir.join(exe_name);
        // Write a dummy non-executable file: only succeeds if `release` fast-path avoids spawning JVM.
        std::fs::write(&java_exe, b"not-a-real-binary").unwrap();
        std::fs::write(
            dir.join("release"),
            "IMPLEMENTOR=\"Eclipse Adoptium\"\nJAVA_VERSION=\"21.0.5\"\nOS_ARCH=\"amd64\"\n",
        )
        .unwrap();

        let info = JavaDiscovery::probe(&java_exe).expect("should resolve from release file");
        assert_eq!(info.major, 21);
        assert_eq!(info.version_string, "21.0.5");
        assert_eq!(info.path, java_exe);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn discovers_macos_jdk_bundle_layout_without_spawning_jvm() {
        let dir =
            std::env::temp_dir().join(format!("mcw_java_macos_bundle_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let home_dir = dir.join("temurin-21.jdk").join("Contents").join("Home");
        let bin_dir = home_dir.join("bin");
        std::fs::create_dir_all(&bin_dir).unwrap();
        let exe_name = if cfg!(windows) { "java.exe" } else { "java" };
        let java_exe = bin_dir.join(exe_name);
        std::fs::write(&java_exe, b"not-a-real-binary").unwrap();
        std::fs::write(
            home_dir.join("release"),
            "IMPLEMENTOR=\"Eclipse Adoptium\"\nJAVA_VERSION=\"21.0.6\"\nOS_ARCH=\"aarch64\"\n",
        )
        .unwrap();

        let found = JavaDiscovery::discover_in_dir(&dir);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].major, 21);
        assert_eq!(found[0].version_string, "21.0.6");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
