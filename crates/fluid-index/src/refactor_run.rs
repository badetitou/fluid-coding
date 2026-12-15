//! One refactoring-aware review answer: the base model, detection, annotations (ADR-0086).

use fluid_core::{GitError, plugins::result_shapes::PluginAnnotations};

use crate::{
    ModelError, ModelIndex, refactor_annotations, refactor_base,
    refactor_report::{self, RefactorError},
};

#[derive(Debug, thiserror::Error)]
pub enum RefactorRunError {
    #[error("the change against `{base}` could not be read: {source}")]
    Git {
        base: String,
        #[source]
        source: GitError,
    },
    #[error(transparent)]
    Model(#[from] ModelError),
    #[error(transparent)]
    Detect(#[from] RefactorError),
}

impl RefactorRunError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Git { .. } => "refactor_git",
            Self::Model(error) => error.code(),
            Self::Detect(_) => "refactor_detect",
        }
    }
}

fn detected(
    index: &ModelIndex,
    base: &str,
) -> Result<(refactor_report::Refactorings, Vec<fluid_core::FileDiff>), RefactorRunError> {
    let git = |source| RefactorRunError::Git {
        base: base.to_string(),
        source,
    };
    let files = refactor_base::changed_files(index.root(), base).map_err(git)?;
    let overrides = refactor_base::overrides(index.root(), base, &files).map_err(git)?;
    let overridden = index.base_model(&overrides)?;
    for warning in &overridden.report.warnings {
        tracing::warn!(%warning, "refactorings: base model warning");
    }
    let mut found = refactor_report::detect(&overridden.model, index.model())?;
    if !overridden.report.unsupported.is_empty() {
        found.scope = format!(
            "{} (not looked at: {})",
            found.scope,
            overridden.report.unsupported.join(", ")
        );
    }
    Ok((found, files))
}

/// The `refactorings` annotations of the working tree of `index` against `base`. Blocking: call it off
/// the async runtime. A change with no file differing from `base` answers an empty, scoped list.
pub fn refactoring_annotations(
    index: &ModelIndex,
    base: &str,
) -> Result<PluginAnnotations, RefactorRunError> {
    let (found, files) = detected(index, base)?;
    Ok(refactor_annotations::annotate(&found, &files))
}

/// The files the change `exact`ly moved, for review marks to follow (ADR-0065 amendment): `move-file`
/// steps that are `exact` and not approximate, between two different paths. Blocking.
pub fn exact_file_moves(
    index: &ModelIndex,
    base: &str,
) -> Result<Vec<fluid_core::FileMove>, RefactorRunError> {
    let (found, _) = detected(index, base)?;
    Ok(refactor_report::exact_file_moves(&found))
}
