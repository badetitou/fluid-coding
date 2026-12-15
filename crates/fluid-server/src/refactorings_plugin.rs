//! The built-in `refactorings` Analysis plugin (ADR-0086): result `refactorings.annotations` is the
//! `annotations` shape (ADR-0066) with a `fold` per rename or move that is certainly noise and a `chip`
//! per detected step. It reads the Model's checkout against the review base; a detection that fails
//! answers `failed` with its code, never an invented "no refactoring".

use std::sync::Arc;

use fluid_core::{
    AnalysisError, AnalysisFuture, AnalysisOutput, AnalysisPort, AnalysisRequest, AnalysisState,
    CURRENT_CONTRACT_VERSION, PluginHost, PluginKind, PluginManifest, PluginPermission,
    PluginResult, PluginRuntime, analysis_result as result,
};
use tokio::sync::Mutex;

use crate::model_service::{ModelService, Snapshot};

/// Id of the built-in refactorings analysis plugin.
pub(crate) const REFACTORINGS_PLUGIN_ID: &str = "refactorings";

pub(crate) fn refactorings_manifest() -> PluginManifest {
    PluginManifest {
        id: REFACTORINGS_PLUGIN_ID.into(),
        label: "Refactorings".into(),
        kind: PluginKind::Analysis,
        version: "0.1.0".into(),
        capabilities: vec!["annotations".into()],
        config: None,
        runtime: PluginRuntime::Native,
        host: PluginHost::Server,
        entry: "model-refactor".into(),
        permissions: vec![PluginPermission::WorkspaceRead],
        slots: Vec::new(),
        contract_version: CURRENT_CONTRACT_VERSION,
        consumes: Vec::new(),
        inspect: None,
    }
}

/// The last answer, kept for the Model generation and base it was computed for.
type Cached = Option<((String, String), PluginResult)>;

pub(crate) struct RefactoringsPlugin {
    model: Arc<ModelService>,
    cache: Mutex<Cached>,
}

impl RefactoringsPlugin {
    pub(crate) fn new(model: Arc<ModelService>) -> Self {
        Self {
            model,
            cache: Mutex::new(None),
        }
    }
}

fn pending(state: AnalysisState) -> AnalysisOutput {
    AnalysisOutput::Plugin(Box::new(PluginResult {
        state,
        data: serde_json::Value::Null,
    }))
}

impl AnalysisPort for RefactoringsPlugin {
    fn manifest(&self) -> PluginManifest {
        refactorings_manifest()
    }

    fn results(&self) -> Vec<String> {
        vec![result::REFACTORINGS_ANNOTATIONS.into()]
    }

    fn run<'a>(&'a self, request: AnalysisRequest) -> AnalysisFuture<'a> {
        Box::pin(async move {
            if request.result != result::REFACTORINGS_ANNOTATIONS {
                return Err(AnalysisError::UnknownResult {
                    plugin: REFACTORINGS_PLUGIN_ID.into(),
                    result: request.result,
                });
            }
            let (generation, index) = match self.model.snapshot().await {
                Snapshot::Ready { generation, index } => (generation, index),
                Snapshot::Indexing { .. } => return Ok(pending(AnalysisState::Indexing)),
                Snapshot::Failed(_) => return Ok(pending(AnalysisState::Failed)),
            };
            let base = request.base.unwrap_or_else(|| "HEAD".into());
            let key = (generation, base.clone());
            if let Some((cached, answer)) = self.cache.lock().await.as_ref()
                && *cached == key
            {
                return Ok(AnalysisOutput::Plugin(Box::new(answer.clone())));
            }
            let computed = tokio::task::spawn_blocking(move || {
                let index = index
                    .lock()
                    .map_err(|_| "model lock poisoned".to_string())?;
                fluid_index::refactoring_annotations(&index, &base).map_err(|error| {
                    tracing::warn!(code = error.code(), %error, "refactorings failed");
                    error.to_string()
                })
            })
            .await
            .map_err(|error| AnalysisError::Internal {
                code: None,
                message: format!("refactorings task stopped: {error}"),
            })?;
            let answer = match computed {
                Ok(annotations) => PluginResult {
                    state: AnalysisState::Ready,
                    data: serde_json::to_value(annotations).map_err(|error| {
                        AnalysisError::Internal {
                            code: None,
                            message: error.to_string(),
                        }
                    })?,
                },
                Err(message) => PluginResult {
                    state: AnalysisState::Failed,
                    data: serde_json::json!({ "error": message }),
                },
            };
            if answer.state == AnalysisState::Ready {
                *self.cache.lock().await = Some((key, answer.clone()));
            }
            Ok(AnalysisOutput::Plugin(Box::new(answer)))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_a_native_built_in_with_no_new_permission() {
        let plugin = RefactoringsPlugin::new(Arc::new(ModelService::default()));
        assert_eq!(plugin.results(), ["refactorings.annotations"]);
        let manifest = plugin.manifest();
        assert_eq!(manifest.permissions, [PluginPermission::WorkspaceRead]);
        manifest.validate().expect("valid manifest");
    }

    #[tokio::test]
    async fn another_result_is_unknown_and_no_project_is_a_failed_state_not_an_empty_answer() {
        let plugin = RefactoringsPlugin::new(Arc::new(ModelService::default()));
        assert!(matches!(
            plugin.run(AnalysisRequest::new("refactorings.other")).await,
            Err(AnalysisError::UnknownResult { .. })
        ));
        let answer = plugin
            .run(AnalysisRequest::new(result::REFACTORINGS_ANNOTATIONS))
            .await
            .expect("answer");
        assert_eq!(answer.state(), AnalysisState::Failed);
    }
}
