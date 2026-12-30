use crate::{atomic_write_json, LauncherPaths, Result, StorageError};
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

const ACQUIRE_ATTEMPTS: usize = 5;
const PREPARING_TIMEOUT_SECS: u64 = 600;
const MALFORMED_GRACE_SECS: u64 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LockState {
    Preparing,
    Running,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunningInstanceInfo {
    pub schema_version: u32,
    pub token: String,
    pub instance_id: String,
    pub state: LockState,
    pub launcher_pid: u32,
    pub minecraft_pid: Option<u32>,
    pub updated_at_epoch: u64,
}

pub struct InstanceRunLock {
    pub instance_id: String,
    lock_path: PathBuf,
    token: String,
    released: bool,
}

impl InstanceRunLock {
    pub fn lock_path_for(paths: &LauncherPaths, instance_id: &str) -> PathBuf {
        paths
            .instance_locks_root
            .join(format!("{instance_id}.lock"))
    }

    pub fn acquire(paths: &LauncherPaths, instance_id: &str) -> Result<Self> {
        fs::create_dir_all(&paths.instance_locks_root).map_err(|source| StorageError::Io {
            path: paths.instance_locks_root.display().to_string(),
            source,
        })?;

        let lock_path = Self::lock_path_for(paths, instance_id);
        let token = Uuid::new_v4().simple().to_string();
        let payload = RunningInstanceInfo {
            schema_version: 1,
            token: token.clone(),
            instance_id: instance_id.to_string(),
            state: LockState::Preparing,
            launcher_pid: std::process::id(),
            minecraft_pid: None,
            updated_at_epoch: now_epoch_secs(),
        };
        let bytes = serde_json::to_vec_pretty(&payload).map_err(|source| StorageError::Json {
            path: lock_path.display().to_string(),
            source,
        })?;

        for _ in 0..ACQUIRE_ATTEMPTS {
            match OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&lock_path)
            {
                Ok(mut file) => {
                    file.write_all(&bytes).map_err(|source| StorageError::Io {
                        path: lock_path.display().to_string(),
                        source,
                    })?;
                    return Ok(Self {
                        instance_id: instance_id.to_string(),
                        lock_path,
                        token,
                        released: false,
                    });
                }
                Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {
                    if Self::is_lock_file_active(&lock_path) {
                        return Err(StorageError::InstanceAlreadyRunning(
                            instance_id.to_string(),
                        ));
                    }
                    // Stale lock — remove and retry.
                    let _ = fs::remove_file(&lock_path);
                }
                Err(source) => {
                    return Err(StorageError::Io {
                        path: lock_path.display().to_string(),
                        source,
                    });
                }
            }
        }

        Err(StorageError::InstanceAlreadyRunning(
            instance_id.to_string(),
        ))
    }

    pub fn mark_running(&self, minecraft_pid: u32) -> Result<()> {
        let payload = RunningInstanceInfo {
            schema_version: 1,
            token: self.token.clone(),
            instance_id: self.instance_id.clone(),
            state: LockState::Running,
            launcher_pid: std::process::id(),
            minecraft_pid: Some(minecraft_pid),
            updated_at_epoch: now_epoch_secs(),
        };
        atomic_write_json(&self.lock_path, &payload)
    }

    pub fn release(&mut self) {
        if self.released {
            return;
        }
        self.released = true;
        if let Some(info) = Self::read_info(&self.lock_path) {
            if info.token == self.token {
                let _ = fs::remove_file(&self.lock_path);
            }
        }
    }

    pub fn is_running(paths: &LauncherPaths, instance_id: &str) -> bool {
        let lock_path = Self::lock_path_for(paths, instance_id);
        Self::is_lock_file_active(&lock_path)
    }

    pub fn inspect(paths: &LauncherPaths, instance_id: &str) -> Option<RunningInstanceInfo> {
        let lock_path = Self::lock_path_for(paths, instance_id);
        Self::inspect_lock_file(&lock_path)
    }

    /// Reconcile and remove stale `.lock` files whose owning launcher/game process has exited.
    pub fn reconcile_stale_locks(paths: &LauncherPaths) -> Vec<String> {
        let Ok(entries) = fs::read_dir(&paths.instance_locks_root) else {
            return Vec::new();
        };
        let mut stale = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("lock") {
                continue;
            }
            if !Self::is_lock_file_active(&path) && fs::remove_file(&path).is_ok() {
                let id = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("unknown")
                    .to_string();
                stale.push(id);
            }
        }
        stale.sort();
        stale
    }

    fn read_info(lock_path: &Path) -> Option<RunningInstanceInfo> {
        let raw = fs::read_to_string(lock_path).ok()?;
        serde_json::from_str(&raw).ok()
    }

    fn inspect_lock_file(lock_path: &Path) -> Option<RunningInstanceInfo> {
        let meta = fs::metadata(lock_path).ok()?;
        let age_secs = meta
            .modified()
            .ok()
            .and_then(|m| SystemTime::now().duration_since(m).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let info = Self::read_info(lock_path)?;
        Self::is_info_active(&info, age_secs).then_some(info)
    }

    fn is_info_active(info: &RunningInstanceInfo, age_secs: u64) -> bool {
        match info.state {
            LockState::Preparing => {
                if age_secs > PREPARING_TIMEOUT_SECS {
                    return false;
                }
                is_pid_alive(info.launcher_pid)
            }
            LockState::Running => {
                if let Some(mc_pid) = info.minecraft_pid {
                    is_pid_alive(mc_pid)
                } else {
                    is_pid_alive(info.launcher_pid)
                }
            }
        }
    }

    fn is_lock_file_active(lock_path: &Path) -> bool {
        let Ok(meta) = fs::metadata(lock_path) else {
            return false;
        };
        let age_secs = meta
            .modified()
            .ok()
            .and_then(|m| SystemTime::now().duration_since(m).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);

        let Some(info) = Self::read_info(lock_path) else {
            // Grace period for a lock file currently being written.
            return age_secs < MALFORMED_GRACE_SECS;
        };

        Self::is_info_active(&info, age_secs)
    }
}

impl Drop for InstanceRunLock {
    fn drop(&mut self) {
        self.release();
    }
}

fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn is_pid_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    if pid == std::process::id() {
        return true;
    }
    #[cfg(windows)]
    {
        const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
        const STILL_ACTIVE: u32 = 259;
        const ERROR_ACCESS_DENIED: u32 = 5;
        extern "system" {
            fn OpenProcess(access: u32, inherit_handle: i32, pid: u32) -> *mut core::ffi::c_void;
            fn GetExitCodeProcess(process: *mut core::ffi::c_void, exit_code: *mut u32) -> i32;
            fn CloseHandle(handle: *mut core::ffi::c_void) -> i32;
            fn GetLastError() -> u32;
        }
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle.is_null() {
                return GetLastError() == ERROR_ACCESS_DENIED;
            }
            let mut exit_code: u32 = 0;
            let ok = GetExitCodeProcess(handle, &mut exit_code);
            CloseHandle(handle);
            ok != 0 && exit_code == STILL_ACTIVE
        }
    }
    #[cfg(unix)]
    {
        if pid > i32::MAX as u32 {
            return false;
        }
        extern "C" {
            fn kill(pid: i32, sig: i32) -> i32;
        }
        const EPERM: i32 = 1;
        let rc = unsafe { kill(pid as i32, 0) };
        rc == 0 || std::io::Error::last_os_error().raw_os_error() == Some(EPERM)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn run_lock_blocks_duplicate_and_releases_on_drop() {
        let dir = tempdir().unwrap();
        let paths = LauncherPaths::portable(dir.path());
        paths.initialize().unwrap();

        {
            let lock = InstanceRunLock::acquire(&paths, "survival").unwrap();
            assert!(InstanceRunLock::is_running(&paths, "survival"));
            assert!(matches!(
                InstanceRunLock::acquire(&paths, "survival"),
                Err(StorageError::InstanceAlreadyRunning(_))
            ));
            lock.mark_running(std::process::id()).unwrap();
            let info = InstanceRunLock::inspect(&paths, "survival").unwrap();
            assert_eq!(info.state, LockState::Running);
        }

        // Dropped -> released
        assert!(!InstanceRunLock::is_running(&paths, "survival"));
        assert!(InstanceRunLock::acquire(&paths, "survival").is_ok());
    }

    #[test]
    fn pid_liveness_checks_current_zero_and_nonexistent() {
        assert!(is_pid_alive(std::process::id()));
        assert!(!is_pid_alive(0));
        assert!(!is_pid_alive(u32::MAX));
    }
}
