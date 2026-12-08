//! The empty directory an AI review agent runs in (#319). The agent gets no checkout: its own tools
//! find nothing to read (no `.env`, no project `.claude/settings.json`, `.mcp.json` or `opencode.json`
//! to read or to pre-approve anything), because the prompt already carries the whole diff.
//!
//! It is created directly under the system temp directory with a random name, mode 0700, by a plain
//! `mkdir` that fails when the name exists (so another user cannot plant a directory or a symlink with
//! config in it on a shared `/tmp`; a clash is retried under another name). It is not under the
//! project's `.fluid-coding/`: an agent that looks for its project root upward would find the checkout's
//! config. The guard removes it when dropped, so a timeout, a cancel, a dropped request or a panic leaves
//! nothing behind. After a SIGKILL or a crash an empty `fluid-review-*` directory stays; the next run
//! removes the ones that are empty and older than a day. A non-empty leftover is not touched.

use std::{
    collections::hash_map::RandomState,
    fs,
    hash::{BuildHasher, Hasher},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, SystemTime},
};

/// Directories of crashed runs older than this are removed when a new run starts.
const STALE: Duration = Duration::from_secs(24 * 60 * 60);
const PREFIX: &str = "fluid-review-";
/// Names tried before giving up: a clash is a planted or a very unlucky name, never normal.
const ATTEMPTS: usize = 16;

pub(super) struct Scratch {
    path: PathBuf,
}

/// 64 random bits: `RandomState` is seeded from the operating system, and the counter keeps two calls
/// of one process apart even if the seed were guessed.
fn random_name() -> String {
    static CALLS: AtomicU64 = AtomicU64::new(0);
    let mut hasher = RandomState::new().build_hasher();
    hasher.write_u64(CALLS.fetch_add(1, Ordering::Relaxed));
    hasher.write_u32(std::process::id());
    format!("{PREFIX}{:016x}", hasher.finish())
}

/// Removes the empty run directories that nobody removed (a crash), when they are old enough that no
/// live run can own them. `remove_dir` only removes an empty directory, and only one we may remove.
fn sweep(parent: &Path) {
    let Ok(entries) = fs::read_dir(parent) else {
        return;
    };
    for entry in entries.flatten() {
        if !entry.file_name().to_string_lossy().starts_with(PREFIX) {
            continue;
        }
        let Ok(meta) = fs::symlink_metadata(entry.path()) else {
            continue;
        };
        let old = meta
            .modified()
            .ok()
            .and_then(|modified| SystemTime::now().duration_since(modified).ok())
            .is_some_and(|age| age > STALE);
        if meta.is_dir() && old {
            // Not empty, or not ours: left alone, which is the right answer for both.
            let _ = fs::remove_dir(entry.path());
        }
    }
}

fn make(path: &Path) -> std::io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(path)
}

impl Scratch {
    /// A new, empty, private directory.
    pub(super) fn create() -> std::io::Result<Self> {
        Self::create_in(&std::env::temp_dir())
    }

    fn create_in(parent: &Path) -> std::io::Result<Self> {
        sweep(parent);
        let mut last = None;
        for _ in 0..ATTEMPTS {
            let path = parent.join(random_name());
            match make(&path) {
                Ok(()) => return Ok(Self { path }),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                    last = Some(error);
                }
                Err(error) => return Err(error),
            }
        }
        Err(last.unwrap_or_else(|| std::io::Error::other("no scratch directory name was free")))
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
    fn the_directory_is_empty_private_random_and_gone_when_the_guard_is_dropped() {
        let scratch = Scratch::create().expect("create");
        let path = scratch.path().to_path_buf();
        assert_eq!(path.parent(), Some(std::env::temp_dir().as_path()));
        assert!(
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with(PREFIX))
        );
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
    fn names_are_unpredictable_and_two_runs_never_share_a_directory() {
        assert_ne!(random_name(), random_name());
        let (one, two) = (
            Scratch::create().expect("one"),
            Scratch::create().expect("two"),
        );
        assert_ne!(one.path(), two.path());
    }

    #[cfg(unix)]
    #[test]
    fn a_planted_directory_or_symlink_is_never_adopted() {
        let parent = std::env::temp_dir().join(format!("fluid-scratch-test-{}", random_name()));
        fs::create_dir_all(&parent).expect("parent");
        let target = parent.join("elsewhere");
        fs::create_dir_all(&target).expect("target");
        // Everything an attacker could pre-create is skipped: the real directory is a fresh one.
        let planted = parent.join("planted");
        std::os::unix::fs::symlink(&target, &planted).expect("symlink");
        assert!(make(&planted).is_err(), "mkdir does not follow or reuse it");
        let scratch = Scratch::create_in(&parent).expect("create");
        assert_ne!(scratch.path(), planted);
        assert_eq!(fs::read_dir(&target).expect("read").count(), 0);
        drop(scratch);
        let _ = fs::remove_dir_all(&parent);
    }

    #[test]
    fn only_old_empty_leftovers_are_swept() {
        let parent = std::env::temp_dir().join(format!("fluid-scratch-sweep-{}", random_name()));
        fs::create_dir_all(&parent).expect("parent");
        let fresh = parent.join(format!("{PREFIX}fresh"));
        let full = parent.join(format!("{PREFIX}full"));
        for dir in [&fresh, &full] {
            fs::create_dir_all(dir).expect("dir");
        }
        fs::write(full.join("keep"), "x").expect("file");
        sweep(&parent);
        // Nothing is older than a day here, so nothing goes.
        assert!(fresh.exists() && full.exists());
        let _ = fs::remove_dir_all(&parent);
    }
}
