//! The built-in Analysis plugins (ADR-0064 R4e): `model` and `structure` implement `AnalysisPort`
//! over the services that own the Model, its cache and the I/O. Routes resolve them through
//! `PluginRegistry::analysis(id)`; none calls a service directly.

use std::sync::Arc;

use axum::response::{IntoResponse, Response};
use fluid_core::{
    AnalysisError, AnalysisFuture, AnalysisOutput, AnalysisPort, AnalysisRequest,
    CURRENT_CONTRACT_VERSION, InspectCapability, InspectFuture, InspectSectionAnswer,
    InspectSectionDecl, InspectSectionRequest, PluginHost, PluginKind, PluginManifest,
    PluginPermission, PluginRuntime, analysis_result as result,
};

use crate::{
    AppState, error::ApiError, model_service::ModelService, structure_service::StructureService,
};

/// Id of the built-in Model analysis plugin.
pub(crate) const MODEL_PLUGIN_ID: &str = "model";

/// Model status, and the cycles, degrees and unused entities of the current generation.
pub(crate) struct ModelPlugin {
    model: Arc<ModelService>,
}

impl ModelPlugin {
    pub(crate) fn new(model: Arc<ModelService>) -> Self {
        Self { model }
    }
}

/// The Model plugin's manifest, also what the registry lists when no implementation is bound.
pub(crate) fn model_manifest() -> PluginManifest {
    PluginManifest {
        id: MODEL_PLUGIN_ID.into(),
        label: "Model".into(),
        kind: PluginKind::Analysis,
        version: "0.1.0".into(),
        capabilities: vec!["status".into(), "analysis".into()],
        config: None,
        runtime: PluginRuntime::Native,
        host: PluginHost::Server,
        entry: "model-index".into(),
        permissions: vec![PluginPermission::WorkspaceRead],
        slots: Vec::new(),
        contract_version: CURRENT_CONTRACT_VERSION,
        consumes: Vec::new(),
        inspect: Some(InspectCapability {
            sections: vec![InspectSectionDecl {
                id: "edges".into(),
                title: "Callers and callees".into(),
                kinds: None,
            }],
        }),
    }
}

impl AnalysisPort for ModelPlugin {
    fn manifest(&self) -> PluginManifest {
        model_manifest()
    }

    fn results(&self) -> Vec<String> {
        vec![result::MODEL_STATUS.into(), result::MODEL_ANALYSIS.into()]
    }

    fn run<'a>(&'a self, request: AnalysisRequest) -> AnalysisFuture<'a> {
        Box::pin(async move {
            match request.result.as_str() {
                result::MODEL_STATUS => Ok(AnalysisOutput::ModelStatus(Box::new(
                    self.model.status().await,
                ))),
                result::MODEL_ANALYSIS => {
                    let analysis = self.model.analysis().await?;
                    Ok(AnalysisOutput::ModelAnalysis(Box::new(
                        analysis.as_ref().clone(),
                    )))
                }
                _ => Err(unknown(MODEL_PLUGIN_ID, request)),
            }
        })
    }

    fn inspect_section<'a>(&'a self, request: InspectSectionRequest) -> InspectFuture<'a> {
        Box::pin(crate::inspect_service::model_section(&self.model, request))
    }

    fn refresh(&self) -> AnalysisFuture<'_> {
        Box::pin(async move {
            let status = self.model.refresh().await?;
            Ok(AnalysisOutput::ModelStatus(Box::new(status)))
        })
    }
}

/// Structure's matrix, graph and impact, over the same Model.
pub(crate) struct StructurePlugin {
    model: Arc<ModelService>,
    structure: Arc<StructureService>,
}

impl StructurePlugin {
    pub(crate) fn new(model: Arc<ModelService>, structure: Arc<StructureService>) -> Self {
        Self { model, structure }
    }
}

impl AnalysisPort for StructurePlugin {
    fn manifest(&self) -> PluginManifest {
        fluid_index::structure_plugin_manifest()
    }

    fn results(&self) -> Vec<String> {
        vec![
            result::STRUCTURE_MATRIX.into(),
            result::STRUCTURE_GRAPH.into(),
            result::STRUCTURE_IMPACT.into(),
        ]
    }

    fn inspect_section<'a>(&'a self, request: InspectSectionRequest) -> InspectFuture<'a> {
        Box::pin(async move {
            match request.section.as_str() {
                "placement" => self.structure.inspect_placement(&self.model, request).await,
                other => InspectSectionAnswer::unsupported(
                    "inspect_unsupported",
                    format!("no section `{other}`"),
                ),
            }
        })
    }

    fn run<'a>(&'a self, request: AnalysisRequest) -> AnalysisFuture<'a> {
        Box::pin(async move {
            let model = &self.model;
            match request.result.as_str() {
                result::STRUCTURE_MATRIX => Ok(AnalysisOutput::StructureMatrix(Box::new(
                    self.structure.matrix(model).await,
                ))),
                result::STRUCTURE_GRAPH => Ok(AnalysisOutput::StructureGraph(Box::new(
                    self.structure.graph(model).await,
                ))),
                result::STRUCTURE_IMPACT => Ok(AnalysisOutput::StructureImpact(Box::new(
                    self.structure.impact(model, request.base).await,
                ))),
                _ => Err(unknown(fluid_index::STRUCTURE_PLUGIN_ID, request)),
            }
        })
    }
}

fn unknown(plugin: &str, request: AnalysisRequest) -> AnalysisError {
    AnalysisError::UnknownResult {
        plugin: plugin.into(),
        result: request.result,
    }
}

/// The built-in analyses over the app's Model services. They share the services with the app state,
/// so a registry rebuild never loses a cache.
pub(crate) fn builtin_analyses(
    model: &Arc<ModelService>,
    structure: &Arc<StructureService>,
    ai_review: &Arc<crate::ai_review::AiReviewService>,
) -> Vec<Arc<dyn AnalysisPort>> {
    vec![
        Arc::new(ModelPlugin::new(model.clone())),
        Arc::new(StructurePlugin::new(model.clone(), structure.clone())),
        Arc::new(crate::refactorings_plugin::RefactoringsPlugin::new(
            model.clone(),
        )),
        Arc::new(crate::tags_map_service::TagsMapPlugin::new(model.clone())),
        Arc::new(crate::ai_review::AiReviewPlugin::new(ai_review.clone())),
    ]
}

/// The analyses of a standalone kernel (no app state): fresh services, no project.
#[cfg(test)]
pub(crate) fn standalone_analyses() -> Vec<Arc<dyn AnalysisPort>> {
    builtin_analyses(
        &Arc::new(ModelService::default()),
        &Arc::new(StructureService::default()),
        &Arc::new(crate::ai_review::AiReviewService::default()),
    )
}

impl From<AnalysisError> for ApiError {
    fn from(error: AnalysisError) -> Self {
        let message = error.to_string();
        match error {
            AnalysisError::UnknownResult { .. } => Self::not_found(message),
            AnalysisError::Unsupported { .. } => Self::unprocessable(message),
            AnalysisError::InvalidRequest { .. } => Self::unprocessable(message),
            AnalysisError::NotReady { .. } => Self::conflict(message),
            AnalysisError::Busy { .. } => Self::conflict(message).with_code("analysis_busy"),
            AnalysisError::Unavailable { code, .. } => Self::unavailable(message).with_code(code),
            AnalysisError::Internal {
                code: Some(code), ..
            } => Self::internal(message).with_code(code),
            AnalysisError::Internal { code: None, .. } => Self::internal(message),
        }
    }
}

/// Runs one result of the analysis plugin `id` as the registry holds it, and answers it as the
/// result's own wire type. A plugin that is not bound is a typed 503, never a panic.
pub(crate) async fn answer(
    state: &AppState,
    id: &str,
    request: AnalysisRequest,
) -> Result<Response, ApiError> {
    let port = bound(state, id).await?;
    Ok(axum::Json(port.run(request).await?).into_response())
}

/// Starts the on-demand analysis `id` (the reviewer asked) and answers when it ends. An analysis that is
/// not on demand refuses: nothing but an explicit request reaches an agent.
pub(crate) async fn start(
    state: &AppState,
    id: &str,
    request: AnalysisRequest,
) -> Result<Response, ApiError> {
    let port = bound(state, id).await?;
    if !port.on_demand() {
        return Err(ApiError::unprocessable(format!(
            "analysis `{id}` runs by itself; there is nothing to start"
        )));
    }
    Ok(axum::Json(port.start(request).await?).into_response())
}

/// Stops the on-demand analysis `id`; `false` when it was not running.
pub(crate) async fn cancel(state: &AppState, id: &str) -> Result<bool, ApiError> {
    Ok(bound(state, id).await?.cancel().await)
}

/// Refreshes the analysis plugin `id` and answers its new status.
pub(crate) async fn refresh(state: &AppState, id: &str) -> Result<Response, ApiError> {
    let port = bound(state, id).await?;
    Ok(axum::Json(port.refresh().await?).into_response())
}

async fn bound(state: &AppState, id: &str) -> Result<Arc<dyn AnalysisPort>, ApiError> {
    let plugins = state.plugins().await;
    plugins.registry.analysis(id).ok_or_else(|| {
        ApiError::unavailable(format!("analysis `{id}` is not bound")).with_code("analysis_unbound")
    })
}
