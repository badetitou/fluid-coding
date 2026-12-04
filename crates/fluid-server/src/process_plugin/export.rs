//! What a process Analysis plugin is handed about the Model: the root, the change set and the
//! snapshot file. The file is written once per Model version (by `fluid-index`) and reused by every
//! call on that version. A Model that is indexing or failed is a state, not an error.

use std::path::PathBuf;

use fluid_core::{AnalysisError, AnalysisOutput, AnalysisState, PluginResult};
use serde_json::json;

use crate::model_service::{ModelService, Snapshot};

/// The Model of one generation, ready to hand to a plugin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ModelExport {
    pub(crate) root: PathBuf,
    pub(crate) generation: String,
    pub(crate) snapshot: PathBuf,
    pub(crate) changed_paths: Vec<String>,
    /// Whether this call wrote the snapshot (false: an earlier call on the same version did).
    pub(crate) written: bool,
}

pub(crate) enum Exported {
    Ready(ModelExport),
    /// The Model has no answer yet: the state to return in place of the plugin's.
    NotReady(AnalysisOutput),
}

fn state(state: AnalysisState, data: serde_json::Value) -> Exported {
    Exported::NotReady(AnalysisOutput::Plugin(Box::new(PluginResult {
        state,
        data,
    })))
}

/// The ready Model's export for the change set against `base` (`None`: the working tree).
pub(crate) async fn export(
    model: &ModelService,
    base: Option<String>,
) -> Result<Exported, AnalysisError> {
    let (generation, index) = match model.snapshot().await {
        Snapshot::Indexing { .. } => return Ok(state(AnalysisState::Indexing, json!(null))),
        Snapshot::Failed(status) => {
            let code = status.error_code.unwrap_or_else(|| "model_failed".into());
            let message = status.error.unwrap_or_default();
            return Ok(state(
                AnalysisState::Failed,
                json!({ "code": code, "message": message }),
            ));
        }
        Snapshot::Ready { generation, index } => (generation, index),
    };
    let wanted = generation.clone();
    let built = tokio::task::spawn_blocking(move || {
        let index = index
            .lock()
            .map_err(|_| "the model lock is poisoned".to_string())?;
        let file = index
            .ensure_snapshot(&wanted)
            .map_err(|error| format!("cannot write the model snapshot: {error}"))?;
        let changed_paths = index.changed_paths(base.as_deref())?;
        Ok::<_, String>(ModelExport {
            root: index.root().to_path_buf(),
            generation: wanted,
            snapshot: file.path,
            changed_paths,
            written: file.written,
        })
    })
    .await;
    match built {
        Ok(Ok(export)) => Ok(Exported::Ready(export)),
        Ok(Err(message)) => Err(AnalysisError::Internal {
            code: Some("model_export_failed"),
            message,
        }),
        Err(error) => Err(AnalysisError::Internal {
            code: Some("model_export_failed"),
            message: format!("the model export stopped: {error}"),
        }),
    }
}
