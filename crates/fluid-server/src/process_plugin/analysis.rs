//! `ProcessAnalysis`: any installed `process` Analysis manifest behind `AnalysisPort`, over the
//! shared JSON-RPC client. No per-plugin code: the manifest names the program, the plugin names its
//! results (`analysis/results`) and answers them (`analysis/run`).

use std::sync::Arc;

use fluid_core::{
    AnalysisError, AnalysisFuture, AnalysisOutput, AnalysisPort, AnalysisRequest, PluginManifest,
    PluginResult,
};
use serde_json::{Value, json};

use super::{
    call_blocking,
    client::call,
    error::ProcessError,
    export::{Exported, export},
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

/// `analysis/results` answers an array of `<id>.<result>` names.
fn parse_results(id: &str, reply: &Value) -> Result<Vec<String>, String> {
    let names: Vec<String> = serde_json::from_value(reply.clone())
        .map_err(|_| "`analysis/results` must answer an array of strings".to_string())?;
    let prefix = format!("{id}.");
    match names
        .iter()
        .find(|name| !name.starts_with(&prefix) || name.len() == prefix.len())
    {
        Some(name) => Err(format!(
            "it offers `{name}`, which is not of the form `{id}.<result>`"
        )),
        None => Ok(names),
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
            let reply = call(&self.spec, "analysis/run", params, &[])
                .await
                .map_err(|error| self.fail(error))?;
            let result: PluginResult = serde_json::from_value(reply).map_err(|error| {
                self.fail(ProcessError::BadResult {
                    message: format!("`analysis/run` must answer {{ state, data }}: {error}"),
                })
            })?;
            Ok(AnalysisOutput::Plugin(Box::new(result)))
        })
    }
}
