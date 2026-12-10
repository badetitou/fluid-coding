//! The built-in `ai-review` Analysis plugin (#319, ADR-0066 "AI review"). Result `ai-review.findings`
//! is the `findings` shape. It is on demand: `run` answers from the cache or says `idle`, and only
//! `start` (the reviewer's explicit request) asks the agent. It takes the same `AnalysisRequest` any
//! plugin would and answers `{ state, data }`, so it can move out of the kernel unchanged.

use std::sync::Arc;

use fluid_core::{
    AnalysisError, AnalysisFuture, AnalysisPort, AnalysisRequest, CURRENT_CONTRACT_VERSION,
    CancelFuture, PluginHost, PluginKind, PluginManifest, PluginPermission, PluginRuntime,
    ai_review::ANALYSIS_ID, analysis_result as result,
};

use super::service::AiReviewService;

pub(crate) fn ai_review_manifest() -> PluginManifest {
    PluginManifest {
        id: ANALYSIS_ID.into(),
        label: "AI review".into(),
        kind: PluginKind::Analysis,
        version: "0.1.0".into(),
        capabilities: vec!["findings".into(), "on-demand".into()],
        config: None,
        runtime: PluginRuntime::Native,
        host: PluginHost::Server,
        entry: "agent".into(),
        permissions: vec![PluginPermission::WorkspaceRead],
        slots: Vec::new(),
        contract_version: CURRENT_CONTRACT_VERSION,
        consumes: Vec::new(),
        inspect: None,
    }
}

pub(crate) struct AiReviewPlugin {
    service: Arc<AiReviewService>,
}

impl AiReviewPlugin {
    pub(crate) fn new(service: Arc<AiReviewService>) -> Self {
        Self { service }
    }
}

fn known(request: &AnalysisRequest) -> Result<(), AnalysisError> {
    if request.result == result::AI_REVIEW_FINDINGS {
        return Ok(());
    }
    Err(AnalysisError::UnknownResult {
        plugin: ANALYSIS_ID.into(),
        result: request.result.clone(),
    })
}

impl AnalysisPort for AiReviewPlugin {
    fn manifest(&self) -> PluginManifest {
        ai_review_manifest()
    }

    fn results(&self) -> Vec<String> {
        vec![result::AI_REVIEW_FINDINGS.into()]
    }

    fn on_demand(&self) -> bool {
        true
    }

    fn run<'a>(&'a self, request: AnalysisRequest) -> AnalysisFuture<'a> {
        Box::pin(async move {
            known(&request)?;
            self.service.peek(&request).await
        })
    }

    fn start<'a>(&'a self, request: AnalysisRequest) -> AnalysisFuture<'a> {
        Box::pin(async move {
            known(&request)?;
            self.service.start(&request).await
        })
    }

    fn cancel(&self) -> CancelFuture<'_> {
        Box::pin(self.service.cancel())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plugin() -> AiReviewPlugin {
        AiReviewPlugin::new(Arc::new(AiReviewService::default()))
    }

    #[test]
    fn it_is_an_on_demand_native_built_in_with_no_new_permission() {
        let plugin = plugin();
        assert!(plugin.on_demand());
        assert_eq!(plugin.results(), ["ai-review.findings"]);
        let manifest = plugin.manifest();
        assert_eq!(manifest.runtime, PluginRuntime::Native);
        assert_eq!(manifest.permissions, [PluginPermission::WorkspaceRead]);
        manifest.validate().expect("valid manifest");
    }

    #[tokio::test]
    async fn another_result_name_is_unknown_for_both_run_and_start() {
        let plugin = plugin();
        for request in [AnalysisRequest::new("ai-review.other")] {
            assert!(matches!(
                plugin.run(request.clone()).await,
                Err(AnalysisError::UnknownResult { .. })
            ));
            assert!(matches!(
                plugin.start(request).await,
                Err(AnalysisError::UnknownResult { .. })
            ));
        }
    }

    #[tokio::test]
    async fn a_kernel_without_app_state_is_a_typed_refusal_not_a_run() {
        let error = plugin()
            .start(AnalysisRequest::new(result::AI_REVIEW_FINDINGS))
            .await
            .expect_err("unattached");
        assert!(matches!(error, AnalysisError::Unavailable { .. }));
        assert!(!plugin().cancel().await);
    }
}
