//! The project's code model, built and kept up to date with `badetitou/model` (ADR-0063 R2).
//!
//! fluid-coding owns no language knowledge and no graph algorithm: `model-factory` detects the
//! languages (`model-detect`), extracts them (tree-sitter and the `model-lang-*` frontends) and
//! updates the result incrementally. This module is the one adapter around that API, so a breaking
//! change in Model is absorbed here.
//!
//! SCIP indexers are off: they run external tools and write `index.scip` into the analysed checkout,
//! which the repository must stay free of (AGENTS.md rule 4). The model is tree-sitter based, with
//! relations resolved by name. `IncrementalBuild` keeps its fragment cache in memory and disables
//! Model's on-disk caches, so nothing is written under the root; the cache lives for the process.

use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use fluid_core::{ModelState, ModelStatus};
use model_factory::{BuildOptions, IncrementalBuild};

/// Why the Model could not be built or updated.
#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    #[error("model root `{path}` is not a directory")]
    RootMissing { path: PathBuf },
    #[error("model build failed for `{path}`: {message}")]
    BuildFailed { path: PathBuf, message: String },
    #[error("model update failed for `{path}`: {message}")]
    UpdateFailed { path: PathBuf, message: String },
    #[error("model analysis failed: {message}")]
    AnalysisFailed { message: String },
}

impl ModelError {
    /// Stable snake_case code for the wire and for logs.
    pub fn code(&self) -> &'static str {
        match self {
            Self::RootMissing { .. } => "model_root_missing",
            Self::BuildFailed { .. } => "model_build_failed",
            Self::UpdateFailed { .. } => "model_update_failed",
            Self::AnalysisFailed { .. } => "model_analysis_failed",
        }
    }
}

/// How the Model is built.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ModelOptions {
    /// Run the SCIP indexers (rust-analyzer, scip-typescript, ...) for compiler-grade relations.
    /// Rust has no tree-sitter frontend in Model 0.10, so Rust code is absent from the Model
    /// without it. Off by default: the indexers are external tools and write into the checkout.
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
        let started = Instant::now();
        let live =
            IncrementalBuild::new(root, build_options(options), &|_| {}).map_err(|error| {
                let error = ModelError::BuildFailed {
                    path: root.to_path_buf(),
                    message: format!("{error:#}"),
                };
                tracing::warn!(code = error.code(), %error, "model build failed");
                error
            })?;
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
        })
    }

    /// Re-reads the checkout and rebuilds only what changed. On error the previous Model stays
    /// available and the call can be retried.
    pub fn update(&mut self) -> Result<ModelUpdate, ModelError> {
        let update = self.live.update(&|_| {}).map_err(|error| {
            let error = ModelError::UpdateFailed {
                path: self.root.clone(),
                message: format!("{error:#}"),
            };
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

    pub(crate) fn model(&self) -> &model_factory::Model {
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

fn build_options(options: ModelOptions) -> BuildOptions {
    BuildOptions {
        scip: options.scip,
        ..BuildOptions::default()
    }
}
