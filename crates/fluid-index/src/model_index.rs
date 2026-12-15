//! The project's code model, built and kept up to date with `badetitou/model` (ADR-0063 R2, R3).
//!
//! fluid-coding owns no language knowledge and no graph algorithm: `model-factory` detects the
//! languages (`model-detect`), extracts them (tree-sitter, including Rust since Model 0.11) and
//! updates the result incrementally. This module is the one adapter around that API, so a breaking
//! change in Model is absorbed here.
//!
//! State stays out of the checkout: the fragment cache is `<root>/.fluid-coding/cache/model/`, SCIP
//! indexes (opt-in) go to Model's default `<git-common-dir>/model/indexes`, and Model's own document
//! cache is off (`cache: None`).

use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

use fluid_core::{CheckoutState, ModelState, ModelStatus, WorkspacePort};
use model_factory::{BuildOptions, IncrementalBuild, index::IndexOptions};

use crate::GitWorkspace;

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
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModelOptions {
    /// Only these `model-detect` language ids; `None` (the server) = everything detected. Benchmarks
    /// and tests use it to isolate one language.
    pub languages: Option<Vec<String>>,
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
    git: Option<CheckoutState>,
    /// Bumped by every update that rebuilt the Model, so a file derived from it (the snapshot a
    /// process plugin reads) is keyed by what it holds, read under the same lock as the Model.
    revision: u64,
    /// Where git facts come from: the Workspace plugin the Model was built with.
    workspace: Arc<dyn WorkspacePort>,
}

impl ModelIndex {
    /// Builds the Model of the checkout at `root`, reading git through the built-in `workspace:git`.
    /// Blocking and CPU-bound: call it off the async runtime.
    pub fn build(root: &Path) -> Result<Self, ModelError> {
        Self::build_with(root, ModelOptions::default(), Arc::new(GitWorkspace))
    }

    /// Like [`Self::build`], with explicit options and the Workspace plugin to read git through.
    pub fn build_with(
        root: &Path,
        options: ModelOptions,
        workspace: Arc<dyn WorkspacePort>,
    ) -> Result<Self, ModelError> {
        if !root.is_dir() {
            return Err(ModelError::RootMissing {
                path: root.to_path_buf(),
            });
        }
        let git = workspace.checkout_state(root);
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
            revision: next_revision(),
            workspace,
        })
        .inspect(|index| crate::model_snapshot::prune_old_runs(index.root()))
    }

    /// Which Model this index holds: unique in the process, new at build and at every update that
    /// rebuilt it.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The Workspace plugin this Model reads git through.
    pub fn workspace(&self) -> &dyn WorkspacePort {
        self.workspace.as_ref()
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
        let now = self.workspace.checkout_state(&self.root);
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
        &mut self,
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
        if update.rebuilt {
            self.revision = next_revision();
        }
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

    /// The Model of a base side that has no checkout: the head's fragments with `overrides` (changed
    /// files at their base content, `None` for a file absent there) swapped in. Only those files are
    /// parsed; this index is untouched and no indexer runs (ADR-0086 §1).
    pub fn base_model(
        &self,
        overrides: &[crate::refactor_base::Override],
    ) -> Result<model_factory::Overridden, ModelError> {
        self.live
            .model_with_overrides(overrides, &|_| {})
            .map_err(|error| ModelError::AnalysisFailed {
                message: format!("base model: {error:#}"),
            })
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

fn next_revision() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

pub(crate) fn clamp(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

/// The fragment cache directory of a root: gitignored, inside the checkout.
pub fn fragment_cache_dir(root: &Path) -> PathBuf {
    root.join(".fluid-coding").join("cache").join("model")
}

fn build_options(root: &Path, options: ModelOptions) -> BuildOptions {
    BuildOptions {
        scip: options.scip,
        languages: options.languages,
        index: IndexOptions {
            output_dir: model_factory::index::default_output_dir(root, "model"),
            ..IndexOptions::default()
        },
        cache: None,
        // Body fingerprints tell a pure move or rename from an edit; refactoring detection folds no
        // span without them (ADR-0086).
        fingerprints: true,
        fragment_cache_dir: Some(fragment_cache_dir(root)),
        ..BuildOptions::default()
    }
}
