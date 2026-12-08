//! The empty directory an AI review agent runs in (#319). The agent gets no checkout: its own tools
//! find nothing to read (no `.env`, no project `.claude/settings.json`, `.mcp.json` or `opencode.json`
//! to read or to pre-approve anything), because the prompt already carries the whole diff.
//!
//! It lives under the system temp directory, not under the project's `.fluid-coding/`: an agent that
//! looks for its project root upward would find the project's own config from inside a checkout. The
//! guard removes the directory when dropped, so a timeout, a cancel, a dropped request or a panic leaves
//! nothing behind; a crash leaves an empty directory, swept by age at the next run.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, SystemTime},
};

/// Directories of crashed runs older than this are removed when a new run starts.
const STALE: Duration = Duration::from_secs(24 * 60 * 60);

pub(super) struct Scratch {
    path: PathBuf,
}

fn parent() -> PathBuf {
    std::env::temp_dir().join("fluid-coding-ai-review")
}

/// Removes the empty run directories that nobody removed (a crash), when they are old enough that no
/// live run can own them.
fn sweep(parent: &Path) {
    let Ok(entries) = fs::read_dir(parent) else {
        return;
    };
    for entry in entries.flatten() {
        let old = entry
            .metadata()
            .and_then(|meta| meta.modified())
            .ok()
            .and_then(|modified| SystemTime::now().duration_since(modified).ok())
            .is_some_and(|age| age > STALE);
        let ours = entry.file_name().to_string_lossy().starts_with("run-");
        // `remove_dir` only removes an empty directory: anything else is not ours to delete.
        if old && ours && fs::remove_dir(entry.path()).is_err() {
            tracing::warn!(path = %entry.path().display(), "ai review: stale scratch directory kept");
        }
    }
}

impl Scratch {
    /// A new, empty, private directory.
    pub(super) fn create() -> std::io::Result<Self> {
        static RUNS: AtomicU64 = AtomicU64::new(0);
        let parent = parent();
        fs::create_dir_all(&parent)?;
        sweep(&parent);
        let path = parent.join(format!(
            "run-{}-{}",
            std::process::id(),
            RUNS.fetch_add(1, Ordering::Relaxed)
        ));
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder.create(&path)?;
        Ok(Self { path })
    }

    pub(super) fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.path)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            tracing::warn!(%error, path = %self.path.display(), "ai review: scratch directory not removed");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_directory_is_empty_private_and_gone_when_the_guard_is_dropped() {
        let scratch = Scratch::create().expect("create");
        let path = scratch.path().to_path_buf();
        assert!(path.is_dir());
        assert_eq!(fs::read_dir(&path).expect("read").count(), 0);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).expect("meta").permissions().mode();
            assert_eq!(mode & 0o077, 0, "no access for group or others");
        }
        // Whatever the agent left in it goes too.
        fs::write(path.join("note"), "x").expect("write");
        drop(scratch);
        assert!(!path.exists());
    }

    #[test]
    fn two_runs_never_share_a_directory() {
        let (one, two) = (
            Scratch::create().expect("one"),
            Scratch::create().expect("two"),
        );
        assert_ne!(one.path(), two.path());
    }
}
