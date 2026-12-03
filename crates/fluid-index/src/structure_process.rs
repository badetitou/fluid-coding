//! Bounded subprocess plumbing for the Structure bridge (ADR-0061).
//!
//! Nothing here knows about matrices: it spawns a command, captures both pipes without deadlocking,
//! kills the child at the deadline, and owns the disposable temporary directory.

use std::{
    fs, io,
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

pub(crate) const STRUCTURE_BINARY: &str = "structure";
const MAX_STDERR_CHARS: usize = 2_000;
const EXTRA_DIRS: &[&str] = &["/opt/homebrew/bin", "/usr/local/bin"];

pub(crate) struct Captured {
    pub(crate) status: Option<ExitStatus>,
    pub(crate) stdout: Vec<u8>,
    pub(crate) stderr: Vec<u8>,
    pub(crate) timed_out: bool,
}

pub(crate) enum ProcessError {
    Spawn(io::Error),
    Wait(io::Error),
    Io(io::Error),
}

pub(crate) fn run(mut command: Command, timeout: Duration) -> Result<Captured, ProcessError> {
    let output = TempDir::new().map_err(ProcessError::Io)?;
    let stdout_path = output.path.join("stdout.log");
    let stderr_path = output.path.join("stderr.log");
    let stdout = fs::File::create(&stdout_path).map_err(ProcessError::Io)?;
    let stderr = fs::File::create(&stderr_path).map_err(ProcessError::Io)?;
    command
        .stdin(Stdio::null())
        .stdout(Stdio::from(stdout))
        .stderr(Stdio::from(stderr));
    let mut child = command.spawn().map_err(ProcessError::Spawn)?;
    let deadline = Instant::now() + timeout;
    let mut status = None;
    let mut timed_out = false;
    loop {
        match child.try_wait() {
            Ok(Some(current)) => {
                status = Some(current);
                break;
            }
            Ok(None) => {}
            Err(source) => {
                kill(&mut child);
                return Err(ProcessError::Wait(source));
            }
        }
        if Instant::now() >= deadline {
            timed_out = true;
            kill(&mut child);
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Ok(Captured {
        status,
        stdout: fs::read(&stdout_path).map_err(ProcessError::Io)?,
        stderr: fs::read(&stderr_path).map_err(ProcessError::Io)?,
        timed_out,
    })
}

fn kill(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

/// Child output is shown in errors, never dumped whole into a log line.
pub(crate) fn truncated(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let mut chars = text.trim().chars();
    let mut kept: String = chars.by_ref().take(MAX_STDERR_CHARS).collect();
    if chars.next().is_some() {
        kept.push('…');
    }
    if kept.is_empty() {
        "no stderr".to_string()
    } else {
        kept
    }
}

/// Find the executable on `PATH` plus the directories a GUI launch often misses.
pub(crate) fn discover_binary() -> PathBuf {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).collect())
        .unwrap_or_default();
    dirs.extend(EXTRA_DIRS.iter().map(PathBuf::from));
    if let Some(home) = std::env::var_os("HOME") {
        let home = PathBuf::from(home);
        dirs.push(home.join(".cargo/bin"));
        dirs.push(home.join(".local/bin"));
    }
    dirs.into_iter()
        .map(|dir| dir.join(STRUCTURE_BINARY))
        .find(|candidate| is_executable(candidate))
        .unwrap_or_else(|| PathBuf::from(STRUCTURE_BINARY))
}

fn is_executable(path: &Path) -> bool {
    let Ok(metadata) = fs::metadata(path) else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

/// A unique directory removed on drop, including after a timeout.
pub(crate) struct TempDir {
    pub(crate) path: PathBuf,
}

impl TempDir {
    pub(crate) fn new() -> io::Result<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let unique = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "fluid-structure-{}-{nanos}-{unique}",
            std::process::id()
        ));
        fs::create_dir(&path)?;
        Ok(Self { path })
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}
