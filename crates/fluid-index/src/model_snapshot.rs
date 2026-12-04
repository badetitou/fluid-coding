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
const STALE_AFTER: Duration = Duration::from_secs(60 * 60);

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

fn file_name(generation: &str) -> String {
    let generation: String = generation
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    format!("{STEM}{}-{generation}.json", run_nonce())
}

impl ModelIndex {
    /// The Model serialized at `<root>/.fluid-coding/cache/model/`, written on the first call for
    /// `generation` and reused after. The write is atomic (temp file, then rename), so a reader never
    /// sees half a file. Callers hold the index lock, which serializes two callers of one generation.
    pub fn ensure_snapshot(&self, generation: &str) -> io::Result<ModelSnapshotFile> {
        let dir = fragment_cache_dir(self.root());
        let path = dir.join(file_name(generation));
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
        prune(&dir, &path);
        Ok(ModelSnapshotFile {
            path,
            written: true,
        })
    }

    /// Paths, relative to the root, that the change set touches: the dirty paths of the working tree
    /// (no `base`), or the files of `git diff <base>`. Sorted. A root outside git has none.
    pub fn changed_paths(&self, base: Option<&str>) -> Result<Vec<String>, String> {
        let mut paths: Vec<String> = match base {
            None => self
                .workspace()
                .checkout_state(self.root())
                .map(|state| {
                    state
                        .dirty
                        .iter()
                        .map(|path| path.to_string_lossy().into_owned())
                        .collect()
                })
                .unwrap_or_default(),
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

/// Removes the snapshots of the Model versions this run has replaced, and the ones an earlier run
/// left more than an hour ago. Failures are logged: a leftover file only costs disk.
fn prune(dir: &Path, keep: &Path) {
    let prefix = format!("{STEM}{}-", run_nonce());
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path == keep || !name.starts_with(STEM) {
            continue;
        }
        let old = entry
            .metadata()
            .and_then(|meta| meta.modified())
            .ok()
            .and_then(|modified| modified.elapsed().ok())
            .is_some_and(|age| age > STALE_AFTER);
        if (name.starts_with(&prefix) || old)
            && let Err(error) = fs::remove_file(&path)
        {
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
        let first = index.ensure_snapshot("model:2").expect("written");
        assert!(first.written);
        assert!(first.path.starts_with(fragment_cache_dir(&root)));
        let stamp = fs::metadata(&first.path).expect("meta").modified().ok();
        let again = index.ensure_snapshot("model:2").expect("reused");
        assert!(!again.written);
        assert_eq!(again.path, first.path);
        assert_eq!(
            fs::metadata(&again.path).expect("meta").modified().ok(),
            stamp
        );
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
    fn a_new_generation_replaces_the_old_file_and_leaves_no_temp_file() {
        let (root, index) = index("next");
        let first = index.ensure_snapshot("model:2").expect("first");
        let second = index.ensure_snapshot("model:3").expect("second");
        assert!(second.written);
        assert_ne!(first.path, second.path);
        assert!(!first.path.exists(), "the replaced version is pruned");
        let names: Vec<String> = fs::read_dir(fragment_cache_dir(&root))
            .expect("dir")
            .filter_map(Result::ok)
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name.starts_with(STEM))
            .collect();
        assert_eq!(names.len(), 1, "{names:?}");
        assert!(names[0].ends_with(".json"), "{names:?}");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_root_outside_git_has_no_changed_paths() {
        let (root, index) = index("paths");
        assert_eq!(index.changed_paths(None), Ok(Vec::new()));
        assert!(index.changed_paths(Some("main")).is_err());
        let _ = fs::remove_dir_all(root);
    }
}
