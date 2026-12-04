//! What a process Analysis plugin reads (ADR-0064 R4g): the Model written with `model-core`'s own
//! serialization under `<root>/.fluid-coding/cache/model/`, once per Model version, and the paths
//! the change set touches. Both are I/O, so they live here and not in `fluid-core`.

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::OnceLock,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use fluid_core::parse_unified_diff;

use crate::model_index::{ModelIndex, fragment_cache_dir};

/// File name stem of a snapshot: `snapshot-<process start>-<generation>.json`.
const STEM: &str = "snapshot-";
/// A snapshot of an earlier server run is removed once it is this old.
const STALE_AFTER: Duration = Duration::from_secs(60);
/// Snapshots of this run kept: the current Model and the one before it.
const KEEP_RECENT: usize = 2;

/// A snapshot file, and whether this call wrote it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelSnapshotFile {
    pub path: PathBuf,
    pub written: bool,
}

/// Nanoseconds at the first use in this process: a generation counter restarts at zero in every
/// run, so the run's start keeps a file of an earlier run from being read as this one's.
fn run_nonce() -> u128 {
    static START: OnceLock<u128> = OnceLock::new();
    *START.get_or_init(|| {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos())
            .unwrap_or_default()
    })
}

fn file_name(revision: u64) -> String {
    format!("{STEM}{}-r{revision}.json", run_nonce())
}

impl ModelIndex {
    /// The Model serialized at `<root>/.fluid-coding/cache/model/`, written on the first call for
    /// this revision of the Model and reused after. The revision is read here, under the lock that
    /// guards the index, so the file is named for what it holds. The write is atomic (temp file,
    /// then rename), so a reader never sees half a file.
    pub fn ensure_snapshot(&self) -> io::Result<ModelSnapshotFile> {
        let dir = fragment_cache_dir(self.root());
        let path = dir.join(file_name(self.revision()));
        if path.is_file() {
            return Ok(ModelSnapshotFile {
                path,
                written: false,
            });
        }
        fs::create_dir_all(&dir)?;
        let temp = path.with_extension("json.tmp");
        let write = || -> io::Result<()> {
            let mut file = io::BufWriter::new(fs::File::create(&temp)?);
            serde_json::to_writer(&mut file, self.model()).map_err(io::Error::other)?;
            file.into_inner().map_err(io::IntoInnerError::into_error)?;
            fs::rename(&temp, &path)
        };
        if let Err(error) = write() {
            // A failed write leaves no partial file behind to be mistaken for a snapshot.
            let _ = fs::remove_file(&temp);
            return Err(error);
        }
        prune_dir(&dir, KEEP_RECENT);
        Ok(ModelSnapshotFile {
            path,
            written: true,
        })
    }

    /// Paths, relative to the root, that the change set touches: the dirty paths of the working tree
    /// (no `base`), or the files of `git diff <base>`. Sorted. A root outside git has none.
    pub fn changed_paths(&self, base: Option<&str>) -> Result<Vec<String>, String> {
        let mut paths: Vec<String> = match base {
            None => match self.workspace().checkout_state(self.root()) {
                Some(state) => state
                    .dirty
                    .iter()
                    .map(|path| path.to_string_lossy().into_owned())
                    .collect(),
                // A root outside git has no change set; a checkout whose status cannot be read is
                // a failure, not an empty change set.
                None if !self.root().join(".git").exists() => Vec::new(),
                None => {
                    let message = format!(
                        "git could not report the changes of `{}`",
                        self.root().display()
                    );
                    tracing::warn!("{message}");
                    return Err(message);
                }
            },
            Some(base) => {
                let patch = self
                    .workspace()
                    .diff_patch(self.root(), base, 0)
                    .map_err(|error| error.to_string())?;
                parse_unified_diff(&patch, "")
                    .into_iter()
                    .map(|file| file.path.trim_start_matches('/').to_string())
                    .collect()
            }
        };
        paths.sort();
        paths.dedup();
        Ok(paths)
    }
}

/// Called when a Model is built: removes snapshots an earlier run left, so they do not wait for
/// the next write.
pub(crate) fn prune_old_runs(root: &Path) {
    prune_dir(&fragment_cache_dir(root), KEEP_RECENT);
}

/// Removes the snapshots of Model versions this run has replaced, except the newest `recent` (a
/// call that began on the previous version may still be reading it), and the ones an earlier run
/// left more than `STALE_AFTER` ago. Failures are logged: a leftover file only costs disk.
fn prune_dir(dir: &Path, recent: usize) {
    let prefix = format!("{STEM}{}-", run_nonce());
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut ours = Vec::new();
    let mut doomed = Vec::new();
    for entry in entries.filter_map(Result::ok) {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with(STEM) {
            continue;
        }
        let modified = entry.metadata().and_then(|meta| meta.modified()).ok();
        if name.starts_with(&prefix) {
            ours.push((modified, entry.path()));
        } else if modified
            .and_then(|modified| modified.elapsed().ok())
            .is_some_and(|age| age > STALE_AFTER)
        {
            doomed.push(entry.path());
        }
    }
    ours.sort_by_key(|(modified, _)| std::cmp::Reverse(*modified));
    doomed.extend(ours.into_iter().skip(recent).map(|(_, path)| path));
    for path in doomed {
        if let Err(error) = fs::remove_file(&path) {
            tracing::warn!(path = %path.display(), %error, "old model snapshot not removed");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index(name: &str) -> (PathBuf, ModelIndex) {
        let root = std::env::temp_dir().join(format!("fluid-snap-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("root");
        fs::write(root.join("a.rs"), "pub fn one() {}\n").expect("source");
        let index = ModelIndex::build(&root).expect("model");
        (root, index)
    }

    #[test]
    fn a_generation_is_written_once_and_reused() {
        let (root, index) = index("once");
        let first = index.ensure_snapshot().expect("written");
        assert!(first.written);
        assert!(first.path.starts_with(fragment_cache_dir(&root)));
        let again = index.ensure_snapshot().expect("reused");
        assert!(!again.written);
        assert_eq!(again.path, first.path);
        let text = fs::read_to_string(&first.path).expect("read");
        let loaded: model_factory::Model =
            serde_json::from_str(&text).expect("model-core reads it");
        assert_eq!(loaded.entity_count(), index.model().entity_count());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn the_contract_fixture_snapshot_is_a_model_core_file() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/contracts/process-plugin-model.json"
        );
        let text = fs::read_to_string(path).expect("fixture");
        let model: model_factory::Model = serde_json::from_str(&text).expect("model-core reads it");
        assert_eq!(model.entity_count(), 2);
        assert_eq!(model.relation_count(), 1);
    }

    #[test]
    fn a_new_revision_keeps_the_previous_file_for_readers_and_prunes_older_ones() {
        let (root, mut index) = index("next");
        let mut files = vec![index.ensure_snapshot().expect("first")];
        for (n, source) in ["pub fn two() {}\n", "pub fn three() {}\n"]
            .iter()
            .enumerate()
        {
            fs::write(root.join("a.rs"), source).expect("edit");
            assert!(index.update().expect("update").rebuilt, "edit {n}");
            let next = index.ensure_snapshot().expect("next");
            assert!(next.written);
            assert!(files.iter().all(|file| file.path != next.path));
            files.push(next);
        }
        assert!(!files[0].path.exists(), "two versions back is pruned");
        assert!(
            files[1].path.exists(),
            "the previous version stays for a reader"
        );
        assert!(files[2].path.exists());
        let names: Vec<String> = fs::read_dir(fragment_cache_dir(&root))
            .expect("dir")
            .filter_map(Result::ok)
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name.starts_with(STEM))
            .collect();
        assert_eq!(names.len(), 2, "{names:?} (and no temp file)");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn snapshots_of_an_earlier_run_are_removed_when_a_model_is_built() {
        let (root, _index) = index("oldrun");
        let dir = fragment_cache_dir(&root);
        let old = dir.join("snapshot-1-r1.json");
        let fresh = dir.join("snapshot-2-r1.json");
        for path in [&old, &fresh] {
            fs::write(path, "{}").expect("file");
        }
        let long_ago = SystemTime::now() - Duration::from_secs(3600);
        fs::File::options()
            .write(true)
            .open(&old)
            .and_then(|file| file.set_modified(long_ago))
            .expect("mtime");
        prune_old_runs(&root);
        assert!(!old.exists(), "an old run's file goes at once");
        assert!(fresh.exists(), "a recent one gets its grace period");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_root_outside_git_has_no_changed_paths() {
        let (root, index) = index("paths");
        assert_eq!(index.changed_paths(None), Ok(Vec::new()));
        assert!(index.changed_paths(Some("main")).is_err());
        // A checkout whose git state cannot be read fails; it does not answer "nothing changed".
        fs::create_dir(root.join(".git")).expect("fake git dir");
        let error = index.changed_paths(None).expect_err("git cannot read it");
        assert!(error.contains("could not report"), "{error}");
        let _ = fs::remove_dir_all(root);
    }
}
