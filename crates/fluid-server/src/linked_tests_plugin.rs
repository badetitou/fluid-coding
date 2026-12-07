//! The built-in `linked-tests` Analysis plugin (#290, ADR-0066): changed entities, the tests that
//! reach them, joined with the review marks. It takes an `AnalysisRequest` and answers the
//! `{ state, data }` of a process plugin, so it can move out of the kernel unchanged once `model:read`
//! exists. The changed entities are Structure's; the walk is `fluid_index::linked_tests_report`.

use std::sync::Arc;

use fluid_core::{
    AnalysisError, AnalysisFuture, AnalysisOutput, AnalysisPort, AnalysisRequest, AnalysisState,
    PluginManifest, PluginResult, StructureState, analysis_result as result,
};
use fluid_index::{LINKED_TESTS_PLUGIN_ID, linked_tests_plugin_manifest, linked_tests_report};

use crate::{
    model_service::{ModelService, Snapshot},
    structure_service::StructureService,
};

pub(crate) struct LinkedTestsPlugin {
    model: Arc<ModelService>,
    structure: Arc<StructureService>,
}

impl LinkedTestsPlugin {
    pub(crate) fn new(model: Arc<ModelService>, structure: Arc<StructureService>) -> Self {
        Self { model, structure }
    }

    async fn report(&self, request: AnalysisRequest) -> Result<PluginResult, AnalysisError> {
        let impact = self.structure.impact(&self.model, request.base).await;
        let state = match impact.header.state {
            StructureState::Ready => AnalysisState::Ready,
            StructureState::Indexing => AnalysisState::Indexing,
            StructureState::Unsupported => AnalysisState::Unsupported,
            StructureState::Failed => AnalysisState::Failed,
        };
        let Some(changed) = impact.impact.map(|impact| impact.changed_entities) else {
            let problem = impact.header.problem;
            let data = serde_json::to_value(problem).unwrap_or_else(|error| {
                tracing::warn!(%error, "linked-tests: the problem could not be serialized");
                serde_json::Value::Null
            });
            return Ok(PluginResult { state, data });
        };
        let Snapshot::Ready { index, .. } = self.model.snapshot().await else {
            return Ok(PluginResult {
                state: AnalysisState::Indexing,
                data: serde_json::Value::Null,
            });
        };
        let review = request.review_state;
        let stopped = || AnalysisError::Internal {
            code: None,
            message: "the linked-tests analysis stopped before it finished".into(),
        };
        tokio::task::spawn_blocking(move || {
            let index = index.lock().ok()?;
            Some(linked_tests_report(
                index.model(),
                &changed,
                review.as_ref(),
            ))
        })
        .await
        .ok()
        .flatten()
        .ok_or_else(|| {
            tracing::error!("linked-tests task stopped");
            stopped()
        })
    }
}

impl AnalysisPort for LinkedTestsPlugin {
    fn manifest(&self) -> PluginManifest {
        linked_tests_plugin_manifest()
    }

    fn results(&self) -> Vec<String> {
        vec![result::LINKED_TESTS_REPORT.into()]
    }

    fn run<'a>(&'a self, request: AnalysisRequest) -> AnalysisFuture<'a> {
        Box::pin(async move {
            if request.result != result::LINKED_TESTS_REPORT {
                return Err(AnalysisError::UnknownResult {
                    plugin: LINKED_TESTS_PLUGIN_ID.into(),
                    result: request.result,
                });
            }
            Ok(AnalysisOutput::Plugin(Box::new(
                self.report(request).await?,
            )))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plugin() -> LinkedTestsPlugin {
        LinkedTestsPlugin::new(
            Arc::new(ModelService::default()),
            Arc::new(StructureService::default()),
        )
    }

    #[tokio::test]
    async fn without_a_model_it_answers_a_state_not_an_empty_table() {
        let out = plugin()
            .run(AnalysisRequest::new(result::LINKED_TESTS_REPORT))
            .await
            .expect("a state");
        assert_ne!(out.state(), AnalysisState::Ready);
    }

    #[tokio::test]
    async fn another_result_name_is_unknown() {
        let error = plugin()
            .run(AnalysisRequest::new("linked-tests.other"))
            .await
            .expect_err("unknown");
        assert!(matches!(error, AnalysisError::UnknownResult { .. }));
    }

    #[test]
    fn it_is_offered_as_one_report_with_no_new_permission() {
        let plugin = plugin();
        assert_eq!(plugin.results(), ["linked-tests.report"]);
        assert_eq!(
            plugin.manifest().permissions,
            [fluid_core::PluginPermission::WorkspaceRead]
        );
    }
}
