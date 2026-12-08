use crate::launcher::LaunchSpec;
use crate::Result;
use std::collections::VecDeque;
use std::fs::{self, File};
use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, BufWriter as AsyncBufWriter};
use tokio::process::{Child, Command};
use tokio::sync::{mpsc, Notify};
use tracing::info;

const LOG_TAIL_CAPACITY: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogStream {
    Stdout,
    Stderr,
}

#[derive(Debug, Clone)]
pub struct LogLine {
    pub stream: LogStream,
    pub text: String,
}

pub trait LogSink: Send + Sync {
    fn on_log(&self, line: LogLine);
}

#[derive(Debug, Default)]
pub struct NoopLogSink;

impl LogSink for NoopLogSink {
    fn on_log(&self, _line: LogLine) {}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitClassification {
    Normal,
    StoppedByUser,
    Crashed,
}

#[derive(Debug, Clone)]
pub struct ProcessExitReport {
    pub pid: u32,
    pub exit_code: Option<i32>,
    pub classification: ExitClassification,
    pub duration_secs: u64,
    pub unsupported_class_version: bool,
    pub tail_logs: Vec<String>,
}

#[cfg(windows)]
struct Win32JobGuard {
    handle: windows_sys::Win32::Foundation::HANDLE,
}

#[cfg(windows)]
unsafe impl Send for Win32JobGuard {}
#[cfg(windows)]
unsafe impl Sync for Win32JobGuard {}

#[cfg(windows)]
impl Win32JobGuard {
    fn attach_pid(pid: u32) -> Option<Self> {
        use std::ptr;
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
            SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        };
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_SET_QUOTA, PROCESS_TERMINATE,
        };

        unsafe {
            let job = CreateJobObjectW(ptr::null(), ptr::null());
            if job.is_null() {
                return None;
            }
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let ok = SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const std::ffi::c_void,
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            );
            if ok == 0 {
                CloseHandle(job);
                return None;
            }

            let proc_handle = OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, 0, pid);
            if proc_handle.is_null() {
                CloseHandle(job);
                return None;
            }
            let assigned = AssignProcessToJobObject(job, proc_handle);
            CloseHandle(proc_handle);
            if assigned == 0 {
                CloseHandle(job);
                return None;
            }
            Some(Self { handle: job })
        }
    }

    fn terminate_tree(&self) {
        use windows_sys::Win32::System::JobObjects::TerminateJobObject;
        unsafe {
            let _ = TerminateJobObject(self.handle, 1);
        }
    }
}

#[cfg(windows)]
impl Drop for Win32JobGuard {
    fn drop(&mut self) {
        use windows_sys::Win32::Foundation::CloseHandle;
        unsafe {
            CloseHandle(self.handle);
        }
    }
}

/// Thread-safe handle to request graceful/forced stop from another task (e.g. GUI Stop button or Ctrl+C).
#[derive(Clone)]
pub struct ProcessControl {
    stop_requested: Arc<AtomicBool>,
    stop_notify: Arc<Notify>,
    #[cfg(windows)]
    job: Arc<Mutex<Option<Win32JobGuard>>>,
}

impl ProcessControl {
    /// Mark stop as user-initiated (prevents false Crash reporting) and terminate the process tree.
    pub fn request_stop(&self) {
        self.stop_requested.store(true, Ordering::SeqCst);
        #[cfg(windows)]
        {
            if let Ok(guard) = self.job.lock() {
                if let Some(ref job) = *guard {
                    job.terminate_tree();
                }
            }
        }
        self.stop_notify.notify_waiters();
    }

    pub fn is_stop_requested(&self) -> bool {
        self.stop_requested.load(Ordering::SeqCst)
    }
}

pub struct SupervisedProcess {
    pid: u32,
    child: Child,
    started_at: Instant,
    control: ProcessControl,
    tail: Arc<Mutex<VecDeque<String>>>,
    stdout_task: Option<tokio::task::JoinHandle<()>>,
    stderr_task: Option<tokio::task::JoinHandle<()>>,
    log_writer_task: Option<tokio::task::JoinHandle<()>>,
}

impl SupervisedProcess {
    pub fn spawn(
        spec: &LaunchSpec,
        log_file_path: Option<&Path>,
        sink: Arc<dyn LogSink>,
    ) -> Result<Self> {
        Self::spawn_with_gpu_preference(spec, log_file_path, sink, false)
    }

    pub fn spawn_with_gpu_preference(
        spec: &LaunchSpec,
        log_file_path: Option<&Path>,
        sink: Arc<dyn LogSink>,
        prefer_dedicated_gpu: bool,
    ) -> Result<Self> {
        let resolved_java = crate::java::prefer_javaw_on_windows(&spec.java_executable);
        crate::gpu::GpuPreferenceManager::apply_windows_java_preference(
            &resolved_java,
            prefer_dedicated_gpu,
        );
        info!(
            java = %resolved_java.display(),
            cwd = %spec.working_dir.display(),
            main_class = %spec.main_class,
            "Spawning supervised Minecraft process"
        );

        let instance_dir = spec.working_dir.parent().unwrap_or(&spec.working_dir);
        let raw_args = spec.full_command_args();
        let compacted_args = crate::compactor::JavaCommandCompactor::prepare(
            &resolved_java,
            &raw_args,
            instance_dir,
            false,
        );

        let (program, final_args, custom_env) =
            crate::launcher::prepare_command_invocation(spec, &resolved_java, compacted_args);

        let mut cmd = Command::new(&program);
        cmd.current_dir(&spec.working_dir)
            .args(final_args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for (k, v) in custom_env {
            cmd.env(k, v);
        }
        #[cfg(target_os = "linux")]
        for (k, v) in crate::gpu::GpuPreferenceManager::linux_gpu_env_vars(prefer_dedicated_gpu) {
            cmd.env(k, v);
        }
        #[cfg(windows)]
        {
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = cmd.spawn()?;
        let pid = child.id().unwrap_or(0);

        #[cfg(windows)]
        let job_guard = if pid > 0 {
            Win32JobGuard::attach_pid(pid)
        } else {
            None
        };

        let (log_tx, log_writer_task) = match log_file_path.and_then(|p| {
            if let Some(parent) = p.parent() {
                let _ = fs::create_dir_all(parent);
            }
            File::create(p).ok()
        }) {
            Some(file) => {
                let (tx, rx) = mpsc::unbounded_channel::<String>();
                let handle = tokio::spawn(run_log_writer(file, rx));
                (Some(tx), Some(handle))
            }
            None => (None, None),
        };

        let tail = Arc::new(Mutex::new(VecDeque::with_capacity(LOG_TAIL_CAPACITY)));

        let stdout_task = child.stdout.take().map(|stdout| {
            let sink = Arc::clone(&sink);
            let tail = Arc::clone(&tail);
            let writer_tx = log_tx.clone();
            tokio::spawn(async move {
                let mut lines = BufReader::new(stdout).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    record_log_line(&tail, writer_tx.as_ref(), &line);
                    sink.on_log(LogLine {
                        stream: LogStream::Stdout,
                        text: line,
                    });
                }
            })
        });

        let stderr_task = child.stderr.take().map(|stderr| {
            let sink = Arc::clone(&sink);
            let tail = Arc::clone(&tail);
            let writer_tx = log_tx.clone();
            tokio::spawn(async move {
                let mut lines = BufReader::new(stderr).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    record_log_line(&tail, writer_tx.as_ref(), &line);
                    sink.on_log(LogLine {
                        stream: LogStream::Stderr,
                        text: line,
                    });
                }
            })
        });
        drop(log_tx);

        let control = ProcessControl {
            stop_requested: Arc::new(AtomicBool::new(false)),
            stop_notify: Arc::new(Notify::new()),
            #[cfg(windows)]
            job: Arc::new(Mutex::new(job_guard)),
        };

        Ok(Self {
            pid,
            child,
            started_at: Instant::now(),
            control,
            tail,
            stdout_task,
            stderr_task,
            log_writer_task,
        })
    }

    pub fn pid(&self) -> u32 {
        self.pid
    }

    pub fn control(&self) -> ProcessControl {
        self.control.clone()
    }

    pub async fn wait(mut self) -> Result<ProcessExitReport> {
        let stop_notified = self.control.stop_notify.notified();
        tokio::pin!(stop_notified);
        stop_notified.as_mut().enable();

        let status = if self.control.is_stop_requested() {
            let _ = self.child.start_kill();
            self.child.wait().await?
        } else {
            tokio::select! {
                res = self.child.wait() => res?,
                _ = &mut stop_notified => {
                    let _ = self.child.start_kill();
                    self.child.wait().await?
                }
            }
        };
        let duration_secs = self.started_at.elapsed().as_secs();

        if let Some(t) = self.stdout_task.take() {
            let _ = t.await;
        }
        if let Some(t) = self.stderr_task.take() {
            let _ = t.await;
        }
        if let Some(t) = self.log_writer_task.take() {
            let _ = t.await;
        }

        let exit_code = status.code();
        let classification = if self.control.is_stop_requested() {
            ExitClassification::StoppedByUser
        } else if exit_code == Some(0) {
            ExitClassification::Normal
        } else {
            ExitClassification::Crashed
        };

        let tail_logs: Vec<String> = self
            .tail
            .lock()
            .map(|q| q.iter().cloned().collect())
            .unwrap_or_default();
        let unsupported_class_version = detect_unsupported_class_version(&tail_logs);

        Ok(ProcessExitReport {
            pid: self.pid,
            exit_code,
            classification,
            duration_secs,
            unsupported_class_version,
            tail_logs,
        })
    }
}

async fn run_log_writer(file: File, mut rx: mpsc::UnboundedReceiver<String>) {
    let mut bw = AsyncBufWriter::with_capacity(64 * 1024, tokio::fs::File::from_std(file));
    let mut dirty = false;
    let mut flush_tick = tokio::time::interval(Duration::from_millis(250));
    flush_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

    loop {
        tokio::select! {
            maybe_line = rx.recv() => {
                let Some(line) = maybe_line else {
                    break;
                };
                let _ = bw.write_all(line.as_bytes()).await;
                let _ = bw.write_all(b"\n").await;
                dirty = true;
                for _ in 0..512 {
                    match rx.try_recv() {
                        Ok(next_line) => {
                            let _ = bw.write_all(next_line.as_bytes()).await;
                            let _ = bw.write_all(b"\n").await;
                        }
                        Err(mpsc::error::TryRecvError::Empty) => {
                            if dirty {
                                let _ = bw.flush().await;
                                dirty = false;
                            }
                            break;
                        }
                        Err(mpsc::error::TryRecvError::Disconnected) => break,
                    }
                }
            }
            _ = flush_tick.tick(), if dirty => {
                let _ = bw.flush().await;
                dirty = false;
            }
        }
    }

    if dirty {
        let _ = bw.flush().await;
    }
}

fn record_log_line(
    tail: &Arc<Mutex<VecDeque<String>>>,
    writer_tx: Option<&mpsc::UnboundedSender<String>>,
    line: &str,
) {
    if let Ok(mut q) = tail.lock() {
        if q.len() >= LOG_TAIL_CAPACITY {
            q.pop_front();
        }
        q.push_back(line.to_string());
    }
    if let Some(tx) = writer_tx {
        let _ = tx.send(line.to_string());
    }
}

pub fn detect_unsupported_class_version(lines: &[String]) -> bool {
    lines.iter().any(|l| {
        l.contains("UnsupportedClassVersionError")
            || l.contains("has been compiled by a more recent version of the Java Runtime")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use tempfile::tempdir;

    struct CollectingSink(Arc<Mutex<Vec<String>>>);
    impl LogSink for CollectingSink {
        fn on_log(&self, line: LogLine) {
            self.0.lock().unwrap().push(line.text);
        }
    }

    #[tokio::test]
    async fn supervises_process_and_streams_live_logs() {
        let dir = tempdir().unwrap();
        let log_path = dir.path().join("latest.log");
        let captured = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::new(CollectingSink(Arc::clone(&captured)));

        let spec = if cfg!(windows) {
            LaunchSpec {
                java_executable: PathBuf::from("cmd"),
                working_dir: dir.path().to_path_buf(),
                jvm_args: vec!["/C".to_string()],
                main_class: "echo".to_string(),
                game_args: vec!["mcw-supervisor-ok".to_string()],
                ..Default::default()
            }
        } else {
            LaunchSpec {
                java_executable: PathBuf::from("sh"),
                working_dir: dir.path().to_path_buf(),
                jvm_args: vec!["-c".to_string()],
                main_class: "echo mcw-supervisor-ok".to_string(),
                game_args: vec![],
                ..Default::default()
            }
        };

        let proc = SupervisedProcess::spawn(&spec, Some(&log_path), sink).unwrap();
        let report = proc.wait().await.unwrap();

        assert_eq!(report.classification, ExitClassification::Normal);
        assert_eq!(report.exit_code, Some(0));
        assert!(captured
            .lock()
            .unwrap()
            .iter()
            .any(|l| l.contains("mcw-supervisor-ok")));
        assert!(fs::read_to_string(&log_path)
            .unwrap()
            .contains("mcw-supervisor-ok"));
    }

    #[test]
    fn detects_unsupported_class_version_error() {
        let logs = vec![
            "Exception in thread \"main\" java.lang.UnsupportedClassVersionError: ...".to_string(),
        ];
        assert!(detect_unsupported_class_version(&logs));
    }
}
