//! The built-in Change Shape analysis (ADR-0066 section 4, issue #291): the changed entities grouped by
//! Structure layer then cell, with review progress. It takes the same `AnalysisRequest` any plugin
//! would, reads Structure through its service, and answers the `groups` display shape as plugin data.

use std::sync::Arc;

use fluid_core::{
    AnalysisError, AnalysisFuture, AnalysisOutput, AnalysisPort, AnalysisRequest, AnalysisState,
    CURRENT_CONTRACT_VERSION, PluginHost, PluginKind, PluginManifest, PluginPermission,
    PluginResult, PluginRuntime, StructureHeader, StructureState, analysis_result as result,
    change_shape,
};

use crate::{model_service::ModelService, structure_service::StructureService};

/// Id of the built-in Change Shape plugin.
pub(crate) const CHANGE_SHAPE_PLUGIN_ID: &str = "change-shape";

pub(crate) fn change_shape_manifest() -> PluginManifest {
    PluginManifest {
        id: CHANGE_SHAPE_PLUGIN_ID.into(),
        label: "Change Shape".into(),
        kind: PluginKind::Analysis,
        version: "0.1.0".into(),
        capabilities: vec!["groups".into()],
        config: None,
        runtime: PluginRuntime::Native,
        host: PluginHost::Server,
        entry: "structure-model".into(),
        permissions: vec![PluginPermission::WorkspaceRead],
        slots: Vec::new(),
        contract_version: CURRENT_CONTRACT_VERSION,
    }
}

pub(crate) struct ChangeShapePlugin {
    model: Arc<ModelService>,
    structure: Arc<StructureService>,
}

impl ChangeShapePlugin {
    pub(crate) fn new(model: Arc<ModelService>, structure: Arc<StructureService>) -> Self {
        Self { model, structure }
    }
}

/// `indexing`, `failed` and `unsupported` are the kernel's to report, never an empty result. A header
/// that says `ready` without a change set is a bug, not an answer: it is a typed internal error.
fn refused(header: &StructureHeader) -> Result<PluginResult, AnalysisError> {
    let state = match header.state {
        StructureState::Indexing => AnalysisState::Indexing,
        StructureState::Unsupported => AnalysisState::Unsupported,
        StructureState::Failed => AnalysisState::Failed,
        StructureState::Ready => {
            tracing::error!(generation = %header.generation, "change shape: ready header without a change set");
            return Err(AnalysisError::Internal {
                code: Some("change_shape_no_change_set"),
                message: "Structure is ready but returned no change set".into(),
            });
        }
    };
    let data = header.problem.as_ref().map_or(
        serde_json::Value::Null,
        |p| serde_json::json!({ "code": p.code, "message": p.message }),
    );
    Ok(PluginResult { state, data })
}

impl AnalysisPort for ChangeShapePlugin {
    fn manifest(&self) -> PluginManifest {
        change_shape_manifest()
    }

    fn results(&self) -> Vec<String> {
        vec![result::CHANGE_SHAPE_GROUPS.into()]
    }

    fn run<'a>(&'a self, request: AnalysisRequest) -> AnalysisFuture<'a> {
        Box::pin(async move {
            if request.result != result::CHANGE_SHAPE_GROUPS {
                return Err(AnalysisError::UnknownResult {
                    plugin: CHANGE_SHAPE_PLUGIN_ID.into(),
                    result: request.result,
                });
            }
            let base = request.base.clone();
            let scope = format!(
                "changed entities against {}",
                base.as_deref().unwrap_or("HEAD")
            );
            let set = match self.structure.change_set(&self.model, base).await {
                Ok(set) => set,
                Err(header) => return Ok(AnalysisOutput::Plugin(Box::new(refused(&header)?))),
            };
            let shape = change_shape(
                &set.entities,
                &set.deleted_files,
                set.changed_files,
                &set.layers,
                request.review_state.as_ref(),
                &scope,
            );
            let data = serde_json::to_value(&shape).map_err(|error| AnalysisError::Internal {
                code: None,
                message: format!("change shape could not be written: {error}"),
            })?;
            Ok(AnalysisOutput::Plugin(Box::new(PluginResult {
                state: AnalysisState::Ready,
                data,
            })))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plugin() -> ChangeShapePlugin {
        ChangeShapePlugin::new(
            Arc::new(ModelService::default()),
            Arc::new(StructureService::default()),
        )
    }

    #[tokio::test]
    async fn a_model_that_is_not_ready_is_the_kernels_typed_state_not_an_empty_result() {
        let answer = plugin()
            .run(AnalysisRequest::new(result::CHANGE_SHAPE_GROUPS))
            .await
            .expect("answer");
        assert_ne!(answer.state(), AnalysisState::Ready);
    }

    #[tokio::test]
    async fn another_result_name_is_unknown() {
        let error = plugin()
            .run(AnalysisRequest::new("change-shape.other"))
            .await
            .expect_err("unknown");
        assert!(matches!(error, AnalysisError::UnknownResult { .. }));
    }

    #[test]
    fn it_is_a_native_built_in_with_no_new_permission() {
        let manifest = change_shape_manifest();
        assert_eq!(manifest.runtime, PluginRuntime::Native);
        assert_eq!(manifest.permissions, [PluginPermission::WorkspaceRead]);
        assert_eq!(plugin().results(), ["change-shape.groups"]);
    }
}
