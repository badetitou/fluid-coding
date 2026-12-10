//! `ProcessAnalysis`: any installed `process` Analysis manifest behind `AnalysisPort`, over the
//! shared JSON-RPC client. No per-plugin code: the manifest names the program, the plugin names its
//! results (`analysis/results`) and answers them (`analysis/run`).

use std::sync::Arc;

use fluid_core::{
    AnalysisError, AnalysisFuture, AnalysisOutput, AnalysisPort, AnalysisRequest, InspectFuture,
    InspectSectionRequest, PluginManifest,
};
use serde_json::json;

use super::{
    client::{call, call_blocking},
    error::ProcessError,
    export::{Exported, export},
    inspect,
    message::{parse_results, parse_run},
    spec::ProcessSpec,
};
use crate::model_service::ModelService;

/// The longest the registry build waits for a plugin to list its results.
pub(crate) const DISCOVERY_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

pub(crate) struct ProcessAnalysis {
    manifest: PluginManifest,
    spec: ProcessSpec,
    results: Vec<String>,
    model: Arc<ModelService>,
}

impl ProcessAnalysis {
    /// Asks the plugin which results it offers. The registry binds a plugin only when it answers, so
    /// this runs the process once per registry build. `Err` is the reason it stays unbound.
    pub(crate) fn discover(
        manifest: PluginManifest,
        spec: ProcessSpec,
        model: Arc<ModelService>,
    ) -> Result<Self, String> {
        let id = manifest.id.clone();
        // Asking is bounded by a short deadline, whatever timeout the plugin's calls get.
        let probe = ProcessSpec {
            timeout: spec.timeout.min(DISCOVERY_TIMEOUT),
            ..spec.clone()
        };
        let reply = call_blocking(&probe, "analysis/results", json!({}), &[])
            .map_err(|error| format!("it did not list its results: {error}"))?;
        let results = parse_results(&id, &reply)?;
        Ok(Self {
            manifest,
            spec,
            results,
            model,
        })
    }

    fn fail(&self, error: ProcessError) -> AnalysisError {
        AnalysisError::Internal {
            code: Some(error.code()),
            message: format!("analysis `{}`: {error}", self.manifest.id),
        }
    }
}

impl AnalysisPort for ProcessAnalysis {
    fn manifest(&self) -> PluginManifest {
        self.manifest.clone()
    }

    fn results(&self) -> Vec<String> {
        self.results.clone()
    }

    fn run<'a>(&'a self, request: AnalysisRequest) -> AnalysisFuture<'a> {
        Box::pin(async move {
            if !self.results.contains(&request.result) {
                return Err(AnalysisError::UnknownResult {
                    plugin: self.manifest.id.clone(),
                    result: request.result,
                });
            }
            let export = match export(&self.model, request.base.clone()).await? {
                Exported::Ready(export) => export,
                Exported::NotReady(output) => return Ok(output),
            };
            let mut params = json!({
                "result": request.result,
                "root": export.root,
                "changedPaths": export.changed_paths,
                "modelSnapshot": export.snapshot,
            });
            if let (Some(base), Some(object)) = (&request.base, params.as_object_mut()) {
                object.insert("base".into(), json!(base));
            }
            if let (Some(review), Some(object)) = (&request.review_state, params.as_object_mut()) {
                object.insert("reviewState".into(), json!(review));
            }
            let reply = call(&self.spec, "analysis/run", params, &[])
                .await
                .map_err(|error| self.fail(error))?;
            let result = parse_run(reply).map_err(|error| self.fail(error))?;
            Ok(AnalysisOutput::Plugin(Box::new(result)))
        })
    }

    fn inspect_section<'a>(&'a self, request: InspectSectionRequest) -> InspectFuture<'a> {
        Box::pin(async move {
            if let Err(answer) = inspect::check_declared(&self.manifest, &request) {
                return *answer;
            }
            let exported = match export(&self.model, None).await {
                Ok(exported) => exported,
                Err(error) => return inspect::failed("model_export_failed", error.to_string()),
            };
            let (not_ready, ready) = match &exported {
                Exported::Ready(export) => (None, Some(export)),
                Exported::NotReady(output) => (Some(output), None),
            };
            if let Some(answer) = inspect::not_servable(&request, not_ready, ready) {
                return answer;
            }
            let Some(export) = ready else {
                return inspect::failed("model_not_ready", "the Model is not ready");
            };
            let mut params = inspect::params(&request, export);
            if let Some(object) = params.as_object_mut() {
                object.insert("modelSnapshot".into(), json!(export.snapshot));
            }
            match call(&self.spec, inspect::METHOD, params, &[]).await {
                Ok(reply) => inspect::parse(reply)
                    .unwrap_or_else(|error| inspect::from_error(&self.manifest.id, &error)),
                Err(error) => inspect::from_error(&self.manifest.id, &error),
            }
        })
    }
}
