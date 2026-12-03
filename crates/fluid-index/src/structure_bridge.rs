//! Run the `structure` CLI as a bounded subprocess (ADR-0061).
//!
//! Structure owns the layer × domain matrix. This adapter keeps process, filesystem and temporary
//! files out of the pure core: it probes a pinned minimum version, analyzes the reviewed worktree
//! through `structure analyze`, validates the JSON and removes every temporary file on success,
//! failure and timeout.

use std::{
    fmt, fs, io,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

use fluid_core::StructureMatrix;

use crate::structure_process::{ProcessError, TempDir, discover_binary, run, truncated};

/// The Structure release whose matrix JSON this bridge was written against.
pub const MINIMUM_STRUCTURE_VERSION: StructureVersion = StructureVersion::new(0, 3, 5);

/// A matrix analysis has 30 seconds to finish before the child is killed.
pub const STRUCTURE_ANALYZE_TIMEOUT: Duration = Duration::from_secs(30);

/// The version probe is bounded separately so a hung binary still fails quickly.
const STRUCTURE_VERSION_TIMEOUT: Duration = Duration::from_secs(5);

/// The install command shown when the binary is missing or too old.
pub const STRUCTURE_INSTALL_COMMAND: &str =
    "cargo install --git https://github.com/badetitou/Structure --tag v0.3.5 structure-cli";

/// The three-number semver prefix Structure prints. Pre-release/build suffixes are ignored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct StructureVersion {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

impl StructureVersion {
    pub const fn new(major: u64, minor: u64, patch: u64) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }
}

impl fmt::Display for StructureVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// Every failure is typed and carries a stable snake_case code for the future HTTP contract.
#[derive(Debug, thiserror::Error)]
pub enum StructureBridgeError {
    #[error(
        "the `structure` binary was not found; install it with `{}`",
        STRUCTURE_INSTALL_COMMAND
    )]
    NotInstalled,
    #[error(
        "structure {found} is older than the required minimum {MINIMUM_STRUCTURE_VERSION}; \
         upgrade with `{}`",
        STRUCTURE_INSTALL_COMMAND
    )]
    UnsupportedVersion { found: StructureVersion },
    #[error("cannot check the structure version: {reason}")]
    VersionProbe { reason: String },
    #[error("cannot start structure: {source}")]
    Spawn {
        #[source]
        source: io::Error,
    },
    #[error("cannot wait for structure: {source}")]
    Wait {
        #[source]
        source: io::Error,
    },
    #[error("structure {operation} timed out after {seconds} s and was killed")]
    Timeout {
        operation: &'static str,
        seconds: u64,
    },
    #[error("structure analyze failed (exit {code}): {stderr}")]
    AnalyzeFailed { code: i32, stderr: String },
    #[error("cannot read the structure matrix `{path}`: {source}")]
    MatrixRead {
        path: String,
        #[source]
        source: io::Error,
    },
    #[error("structure produced an invalid matrix: {reason}; stderr: {stderr}")]
    InvalidMatrix { reason: String, stderr: String },
    #[error("cannot create a temporary directory `{path}`: {source}")]
    Temporary {
        path: String,
        #[source]
        source: io::Error,
    },
}

impl StructureBridgeError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::NotInstalled => "structure_not_installed",
            Self::UnsupportedVersion { .. } => "structure_unsupported_version",
            Self::VersionProbe { .. } => "structure_version_probe_failed",
            Self::Spawn { .. } => "structure_spawn_failed",
            Self::Wait { .. } => "structure_wait_failed",
            Self::Timeout { .. } => "structure_timeout",
            Self::AnalyzeFailed { .. } => "structure_analyze_failed",
            Self::MatrixRead { .. } => "structure_matrix_unreadable",
            Self::InvalidMatrix { .. } => "structure_invalid_matrix",
            Self::Temporary { .. } => "structure_temporary",
        }
    }
}

/// A discovered executable and its checked version.
#[derive(Debug, Clone)]
pub struct StructureBridge {
    binary: PathBuf,
    version: StructureVersion,
    timeout: Duration,
}

impl StructureBridge {
    /// Discover `structure`, then probe its version before any analysis can run.
    pub fn new() -> Result<Self, StructureBridgeError> {
        Self::from_binary(discover_binary())
    }

    /// Use an explicit executable path; the version is still checked.
    pub fn from_binary(binary: impl Into<PathBuf>) -> Result<Self, StructureBridgeError> {
        let binary = binary.into();
        let version = detect_version(&binary)?;
        Ok(Self {
            binary,
            version,
            timeout: STRUCTURE_ANALYZE_TIMEOUT,
        })
    }

    /// Override the analysis timeout (the default is [`STRUCTURE_ANALYZE_TIMEOUT`]).
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    pub fn version(&self) -> StructureVersion {
        self.version
    }

    /// Analyze `worktree` with its own directory as the child's current directory.
    pub fn analyze(&self, worktree: &Path) -> Result<StructureMatrix, StructureBridgeError> {
        let temporary = TempDir::new().map_err(|source| StructureBridgeError::Temporary {
            path: std::env::temp_dir().to_string_lossy().into_owned(),
            source,
        })?;
        let matrix_path = temporary.path.join("matrix.json");
        let mut command = Command::new(&self.binary);
        command
            .current_dir(worktree)
            .arg("analyze")
            .arg(".")
            .arg("-o")
            .arg(&matrix_path);
        let output = run(command, self.timeout).map_err(process_error)?;
        if output.timed_out {
            tracing::warn!(
                seconds = self.timeout.as_secs(),
                "structure analyze timed out; the child was killed"
            );
            return Err(StructureBridgeError::Timeout {
                operation: "analyze",
                seconds: self.timeout.as_secs(),
            });
        }
        let stderr = truncated(&output.stderr);
        let Some(status) = output.status else {
            return Err(StructureBridgeError::Timeout {
                operation: "analyze",
                seconds: self.timeout.as_secs(),
            });
        };
        if !status.success() {
            let code = status.code().unwrap_or(-1);
            tracing::warn!(code, stderr = %stderr, "structure analyze failed");
            return Err(StructureBridgeError::AnalyzeFailed { code, stderr });
        }
        let text = fs::read_to_string(&matrix_path).map_err(|source| {
            StructureBridgeError::MatrixRead {
                path: matrix_path.to_string_lossy().into_owned(),
                source,
            }
        })?;
        let matrix: StructureMatrix = serde_json::from_str(&text).map_err(|error| {
            let reason = error.to_string();
            tracing::warn!(reason = %reason, stderr = %stderr, "structure returned invalid matrix JSON");
            StructureBridgeError::InvalidMatrix {
                reason,
                stderr: stderr.clone(),
            }
        })?;
        matrix.validate().map_err(|reason| {
            tracing::warn!(reason = %reason, stderr = %stderr, "structure returned an invalid matrix");
            StructureBridgeError::InvalidMatrix { reason, stderr }
        })?;
        Ok(matrix)
    }
}

/// Discover `structure` and analyze one reviewed worktree.
pub fn analyze_worktree(worktree: &Path) -> Result<StructureMatrix, StructureBridgeError> {
    StructureBridge::new()?.analyze(worktree)
}

/// The commit a Structure analysis of `worktree` can be cached under: `HEAD`, but only while the
/// worktree is clean. Uncommitted edits change the analysed files without changing the commit or the
/// `git status` text, so a dirty checkout has no key and is analysed on every request. `None` when git
/// cannot answer.
pub fn clean_head_commit(worktree: &Path) -> Option<String> {
    let status = git_stdout(worktree, &["status", "--porcelain"])?;
    if !status.trim().is_empty() {
        return None;
    }
    git_stdout(worktree, &["rev-parse", "HEAD"]).map(|head| head.trim().to_string())
}

fn git_stdout(worktree: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(worktree)
        .args(args)
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

fn detect_version(binary: &Path) -> Result<StructureVersion, StructureBridgeError> {
    let mut command = Command::new(binary);
    command.arg("--version");
    let output = run(command, STRUCTURE_VERSION_TIMEOUT).map_err(process_error)?;
    if output.timed_out {
        return Err(StructureBridgeError::Timeout {
            operation: "version",
            seconds: STRUCTURE_VERSION_TIMEOUT.as_secs(),
        });
    }
    let stderr = truncated(&output.stderr);
    if !output.status.is_some_and(|status| status.success()) {
        let exit = output
            .status
            .and_then(|status| status.code())
            .map_or_else(|| "terminated".to_string(), |code| code.to_string());
        return Err(StructureBridgeError::VersionProbe {
            reason: format!("`structure --version` exited with {exit}: {stderr}"),
        });
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let found = parse_version(&stdout).ok_or_else(|| StructureBridgeError::VersionProbe {
        reason: format!(
            "cannot parse a version from `{}`",
            truncated(&output.stdout)
        ),
    })?;
    if found < MINIMUM_STRUCTURE_VERSION {
        return Err(StructureBridgeError::UnsupportedVersion { found });
    }
    Ok(found)
}

fn process_error(error: ProcessError) -> StructureBridgeError {
    match error {
        ProcessError::Spawn(source) if source.kind() == io::ErrorKind::NotFound => {
            StructureBridgeError::NotInstalled
        }
        ProcessError::Spawn(source) => StructureBridgeError::Spawn { source },
        ProcessError::Wait(source) => StructureBridgeError::Wait { source },
        ProcessError::Io(source) => StructureBridgeError::Temporary {
            path: std::env::temp_dir().to_string_lossy().into_owned(),
            source,
        },
    }
}

fn parse_version(text: &str) -> Option<StructureVersion> {
    text.split_whitespace().find_map(parse_version_token)
}

fn parse_version_token(token: &str) -> Option<StructureVersion> {
    let token = token.strip_prefix('v').unwrap_or(token);
    let core = token.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some(StructureVersion::new(major, minor, patch))
}

#[cfg(test)]
#[path = "structure_bridge_tests.rs"]
mod tests;
