//! `WasmAnalysis`: an installed `wasm` Analysis module behind `AnalysisPort`, over the same messages as
//! a process plugin (`analysis/results`, `analysis/run`). The module has no file access, so the Model
//! snapshot travels inline in the request; the file R4g already writes is read and copied in.

use std::{sync::Arc, time::Duration};

use fluid_core::{
    AnalysisError, AnalysisFuture, AnalysisOutput, AnalysisPort, AnalysisRequest, InspectFuture,
    InspectSectionRequest, PluginManifest, ReviewState,
};
use serde::Serialize;
use serde_json::{Value, json, value::RawValue};
use tokio::{sync::Semaphore, time::timeout};

use super::{error::WasmError, module::WasmModule};
use crate::{
    model_service::ModelService,
    process_plugin::{
        error::ProcessError,
        export::{Exported, ModelExport, export},
        message::{
            CALL_ID, HANDSHAKE_ID, check_handshake, hello, parse_results, parse_run, request_bytes,
        },
    },
};

/// Module calls running at once, across every plugin. Each call can reserve address space for its
/// memory and keeps a blocking-pool thread busy, so the number is bounded.
const MAX_CALLS: usize = 8;
/// How long a call waits for a free slot before it answers `wasm_busy`.
const SLOT_WAIT: Duration = Duration::from_secs(5);
static SLOTS: Semaphore = Semaphore::const_new(MAX_CALLS);

pub(crate) struct WasmAnalysis {
    pub(super) manifest: PluginManifest,
    module: WasmModule,
    results: Vec<String>,
    pub(super) model: Arc<ModelService>,
}

/// The params of `analysis/run`, as `process-plugins.md` names them, with the snapshot inline.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RunParams<'a> {
    result: &'a str,
    root: &'a std::path::Path,
    #[serde(skip_serializing_if = "Option::is_none")]
    base: Option<&'a str>,
    changed_paths: &'a [String],
    model_snapshot: &'a RawValue,
    #[serde(skip_serializing_if = "Option::is_none")]
    review_state: Option<&'a ReviewState>,
}

impl WasmAnalysis {
    /// Compiles the module, checks its handshake and asks which results it offers (two quick calls,
    /// under the discovery deadline). `Err` is the reason it stays unbound.
    pub(crate) fn discover(
        manifest: PluginManifest,
        spec: super::spec::WasmSpec,
        model: Arc<ModelService>,
    ) -> Result<Self, String> {
        let id = manifest.id.clone();
        let module = WasmModule::load(&spec).map_err(|error| error.to_string())?;
        let probe = module.limits().probe();
        let ask = |call_id: u64, method: &str, params: Value| -> Result<Value, WasmError> {
            let bytes = request_bytes(call_id, method, &params)?;
            module.rpc(call_id, &bytes, &probe)
        };
        let reply = ask(HANDSHAKE_ID, "initialize", hello(&id, "analysis"))
            .map_err(|error| format!("its handshake failed: {error}"))?;
        check_handshake(&id, "analysis", &reply).map_err(|error| error.to_string())?;
        let reply = ask(CALL_ID, "analysis/results", json!({}))
            .map_err(|error| format!("it did not list its results: {error}"))?;
        let results = parse_results(&id, &reply)?;
        Ok(Self {
            manifest,
            module,
            results,
            model,
        })
    }

    pub(super) fn fail(&self, error: &WasmError) -> AnalysisError {
        AnalysisError::Internal {
            code: Some(error.code()),
            message: format!("analysis `{}`: {error}", self.manifest.id),
        }
    }

    /// One bounded module call: waits for a free slot, runs the request on the blocking pool.
    pub(super) async fn invoke(&self, bytes: Vec<u8>) -> Result<Value, WasmError> {
        let slot = match timeout(SLOT_WAIT, SLOTS.acquire()).await {
            Ok(Ok(permit)) => permit,
            _ => return Err(WasmError::Busy { limit: MAX_CALLS }),
        };
        let module = self.module.clone();
        tokio::task::spawn_blocking(move || {
            // The slot is held until the module has answered or failed.
            let _slot = slot;
            module.rpc(CALL_ID, &bytes, module.limits())
        })
        .await
        .unwrap_or_else(|error| {
            Err(WasmError::Message(ProcessError::Io {
                message: format!("the call stopped: {error}"),
            }))
        })
    }
}

/// The `analysis/run` request: the export's facts and the snapshot file, copied in as it is.
async fn run_request(
    request: &AnalysisRequest,
    export: &ModelExport,
) -> Result<Vec<u8>, AnalysisError> {
    let failed = |message: String| AnalysisError::Internal {
        code: Some("model_export_failed"),
        message,
    };
    let text = tokio::fs::read(&export.snapshot)
        .await
        .map_err(|error| failed(format!("cannot read the model snapshot: {error}")))?;
    let text = String::from_utf8(text)
        .map_err(|_| failed("the model snapshot is not UTF-8".to_string()))?;
    let snapshot = RawValue::from_string(text)
        .map_err(|error| failed(format!("the model snapshot is not JSON: {error}")))?;
    let params = RunParams {
        result: &request.result,
        root: &export.root,
        base: request.base.as_deref(),
        changed_paths: &export.changed_paths,
        model_snapshot: &snapshot,
        review_state: request.review_state.as_ref(),
    };
    request_bytes(CALL_ID, "analysis/run", &params).map_err(|error| failed(error.to_string()))
}

impl AnalysisPort for WasmAnalysis {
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
            let bytes = run_request(&request, &export).await?;
            let reply = self
                .invoke(bytes)
                .await
                .map_err(|error| self.fail(&error))?;
            let result = parse_run(reply).map_err(|error| self.fail(&WasmError::from(error)))?;
            Ok(AnalysisOutput::Plugin(Box::new(result)))
        })
    }

    fn inspect_section<'a>(&'a self, request: InspectSectionRequest) -> InspectFuture<'a> {
        Box::pin(super::inspect::section(self, request))
    }
}
