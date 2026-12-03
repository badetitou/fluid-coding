//! The project's code model, built and kept up to date with `badetitou/model` (ADR-0063 R2, R3).
//!
//! fluid-coding owns no language knowledge and no graph algorithm: `model-factory` detects the
//! languages (`model-detect`), extracts them (tree-sitter, including Rust since Model 0.11) and
//! updates the result incrementally. This module is the one adapter around that API, so a breaking
//! change in Model is absorbed here.
//!
//! Where state goes (AGENTS.md rule 4: the checkout stays clean):
//! - the per-file fragment cache lives in `<root>/.fluid-coding/cache/model/` (gitignored cache dir),
//!   so a restart re-parses only the files that changed;
//! - SCIP indexes (opt-in, `ModelOptions::scip`) are written to Model's default output directory,
//!   `<git-common-dir>/model/indexes`, outside the working tree. No `index.scip` lands in the root;
//! - Model's own `<git-common-dir>/model` document cache is switched off (`cache: None`).

use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use fluid_core::{ModelState, ModelStatus};
use model_factory::{BuildOptions, IncrementalBuild, index::IndexOptions};

use crate::model_git;

/// Why the Model could not be built or updated.
///
/// Failures of Model carry its stable code (`factory.*`, `scip.*`, `index.*`), never a message to
/// match on.
#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    #[error("model root `{path}` is not a directory")]
    RootMissing { path: PathBuf },
    #[error("model build failed for `{path}`: {message}")]
    BuildFailed {
        path: PathBuf,
        code: &'static str,
        retryable: bool,
        message: String,
    },
    #[error("model update failed for `{path}`: {message}")]
    UpdateFailed {
        path: PathBuf,
        code: &'static str,
        retryable: bool,
        message: String,
    },
    #[error("model analysis failed: {message}")]
    AnalysisFailed { message: String },
}

impl ModelError {
    /// Stable code for the wire and for logs: Model's own code for a build or update failure.
    pub fn code(&self) -> &'static str {
        match self {
            Self::RootMissing { .. } => "model_root_missing",
            Self::BuildFailed { code, .. } | Self::UpdateFailed { code, .. } => code,
            Self::AnalysisFailed { .. } => "model_analysis_failed",
        }
    }

    /// Whether the same call may succeed when retried (Model's `is_retryable`).
    pub fn is_retryable(&self) -> bool {
        matches!(
            self,
            Self::BuildFailed {
                retryable: true,
                ..
            } | Self::UpdateFailed {
                retryable: true,
                ..
            }
        )
    }

    fn build(path: &Path, error: &model_factory::Error) -> Self {
        Self::BuildFailed {
            path: path.to_path_buf(),
            code: error.code(),
            retryable: error.is_retryable(),
            message: format!("{error:#}"),
        }
    }

    fn update(path: &Path, error: &model_factory::Error) -> Self {
        Self::UpdateFailed {
            path: path.to_path_buf(),
            code: error.code(),
            retryable: error.is_retryable(),
            message: format!("{error:#}"),
        }
    }
}

/// How the Model is built.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ModelOptions {
    /// Run the SCIP indexers (rust-analyzer, scip-typescript, ...) for compiler-grade relations.
    /// Off by default: the indexers are external tools and slow; tree-sitter already models Rust,
    /// TypeScript, Java, Python and Pharo, with relations resolved by name.
    pub scip: bool,
}

/// What one [`ModelIndex::update`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelUpdate {
    /// False when no input changed and the Model was kept as is.
    pub rebuilt: bool,
    pub files_changed: usize,
    pub elapsed: Duration,
}

/// A built Model and the retained inputs for incremental updates, for one root.
pub struct ModelIndex {
    root: PathBuf,
    live: IncrementalBuild,
    build_time: Duration,
    /// Git state when the Model was last read, for [`Self::refresh`].
    git: Option<model_git::GitState>,
}

impl ModelIndex {
    /// Builds the Model of the checkout at `root`. Blocking and CPU-bound: call it off the async
    /// runtime.
    pub fn build(root: &Path) -> Result<Self, ModelError> {
        Self::build_with(root, ModelOptions::default())
    }

    /// Like [`Self::build`], with explicit options.
    pub fn build_with(root: &Path, options: ModelOptions) -> Result<Self, ModelError> {
        if !root.is_dir() {
            return Err(ModelError::RootMissing {
                path: root.to_path_buf(),
            });
        }
        let git = model_git::read(root);
        let started = Instant::now();
        let live = IncrementalBuild::new(root, build_options(root, options), &|_| {}).map_err(
            |error| {
                let error = ModelError::build(root, &error);
                tracing::warn!(code = error.code(), %error, "model build failed");
                error
            },
        )?;
        let build_time = started.elapsed();
        for warning in &live.build().warnings {
            tracing::warn!(%warning, "model build warning");
        }
        let model = live.model();
        tracing::info!(
            root = %root.display(),
            entities = model.entity_count(),
            relations = model.relation_count(),
            build_ms = build_time.as_millis() as u64,
            "model built"
        );
        Ok(Self {
            root: root.to_path_buf(),
            live,
            build_time,
            git,
        })
    }

    /// Re-reads the checkout and rebuilds only what changed. On error the previous Model stays
    /// available and the call can be retried.
    pub fn update(&mut self) -> Result<ModelUpdate, ModelError> {
        let update = self.live.update(&|_| {});
        self.finish(update)
    }

    /// Like [`Self::update`], for a caller that knows the changed paths (`git status`): only those
    /// are examined, with no directory walk. The list must be complete.
    pub fn update_paths(&mut self, paths: &[PathBuf]) -> Result<ModelUpdate, ModelError> {
        let update = self.live.update_paths(paths, &|_| {});
        self.finish(update)
    }

    /// Updates from git's view of the checkout when it is usable: the paths dirty now or at the
    /// previous update go to `update_paths`. A moved `HEAD`, a root outside git or a git failure
    /// falls back to a full `update`.
    pub fn refresh(&mut self) -> Result<ModelUpdate, ModelError> {
        let now = model_git::read(&self.root);
        let result = match (&now, &self.git) {
            (Some(now), Some(before)) if now.head == before.head => {
                let paths: Vec<PathBuf> = now.dirty.union(&before.dirty).cloned().collect();
                self.update_paths(&paths)
            }
            _ => self.update(),
        };
        if result.is_ok() {
            self.git = now;
        }
        result
    }

    fn finish(
        &self,
        update: model_factory::Result<model_factory::Update>,
    ) -> Result<ModelUpdate, ModelError> {
        let update = update.map_err(|error| {
            let error = ModelError::update(&self.root, &error);
            tracing::warn!(code = error.code(), %error, "model update failed");
            error
        })?;
        let files_changed =
            update.files.added.len() + update.files.removed.len() + update.files.modified.len();
        tracing::info!(
            rebuilt = update.rebuilt,
            files_changed,
            update_ms = update.elapsed.as_millis() as u64,
            "model updated"
        );
        Ok(ModelUpdate {
            rebuilt: update.rebuilt,
            files_changed,
            elapsed: update.elapsed,
        })
    }

    /// Non-fatal problems of the last build: a missing indexer, an unreadable file.
    pub fn warnings(&self) -> &[String] {
        &self.live.build().warnings
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn model(&self) -> &model_factory::Model {
        self.live.model()
    }

    /// The ready status for `generation`; `update_ms` is the last rebuilding update, if any.
    pub fn status(&self, generation: &str, update_ms: Option<u32>) -> ModelStatus {
        let model = self.model();
        let mut languages: Vec<String> = model
            .languages()
            .iter()
            .map(|language| language.as_str().to_string())
            .collect();
        languages.sort();
        ModelStatus {
            state: ModelState::Ready,
            generation: generation.to_string(),
            error_code: None,
            error: None,
            languages,
            entities: clamp(model.entity_count()),
            relations: clamp(model.relation_count()),
            build_ms: clamp(self.build_time.as_millis() as usize),
            update_ms,
        }
    }
}

pub(crate) fn clamp(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

/// The fragment cache directory of a root: gitignored, inside the checkout.
pub fn fragment_cache_dir(root: &Path) -> PathBuf {
    root.join(".fluid-coding").join("cache").join("model")
}

/// Creates the cache directory with a `.gitignore` of `*`. Model's scan honours `.gitignore`, so
/// without it the cache files written during a build would count as changed inputs
/// (`factory.input_changed`) in a project that does not ignore `.fluid-coding`; the same file keeps
/// the cache out of `git status`.
fn prepare_cache_dir(root: &Path) -> Option<PathBuf> {
    let dir = fragment_cache_dir(root);
    let prepared = fs::create_dir_all(&dir).and_then(|()| {
        let ignore = dir.join(".gitignore");
        if ignore.exists() {
            Ok(())
        } else {
            fs::write(ignore, "*\n")
        }
    });
    match prepared {
        Ok(()) => Some(dir),
        Err(error) => {
            tracing::warn!(dir = %dir.display(), %error, "model fragment cache disabled");
            None
        }
    }
}

fn build_options(root: &Path, options: ModelOptions) -> BuildOptions {
    BuildOptions {
        scip: options.scip,
        index: IndexOptions {
            output_dir: model_factory::index::default_output_dir(root, "model"),
            ..IndexOptions::default()
        },
        cache: None,
        fragment_cache_dir: prepare_cache_dir(root),
        ..BuildOptions::default()
    }
}
