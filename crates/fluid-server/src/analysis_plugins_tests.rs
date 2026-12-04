//! The structure and model routes go through the registry's Analysis plugins, not the services.

use std::{fs, sync::Arc};

use axum::http::StatusCode;
use fluid_core::{
    AnalysisError, AnalysisFuture, AnalysisOutput, AnalysisPort, AnalysisRequest, PluginManifest,
    StructureMatrixResponse, StructureState, analysis_result as result,
};

use crate::{AppState, plugin_registry, routes::test_support::get_on};

/// Answers `structure.matrix` with a fixed `unsupported` header; offers nothing else.
struct FakeStructure;

impl AnalysisPort for FakeStructure {
    fn manifest(&self) -> PluginManifest {
        fluid_index::structure_plugin_manifest()
    }

    fn results(&self) -> Vec<String> {
        vec![result::STRUCTURE_MATRIX.into()]
    }

    fn run<'a>(&'a self, request: AnalysisRequest) -> AnalysisFuture<'a> {
        Box::pin(async move {
            if request.result != result::STRUCTURE_MATRIX {
                return Err(AnalysisError::UnknownResult {
                    plugin: "structure".into(),
                    result: request.result,
                });
            }
            let header = fluid_index::structure_header(
                StructureState::Unsupported,
                "fake:7",
                vec!["cobol".into()],
                None,
            );
            Ok(AnalysisOutput::StructureMatrix(Box::new(
                StructureMatrixResponse {
                    header,
                    matrix: None,
                },
            )))
        })
    }
}

async fn state(name: &str, analyses: Vec<Arc<dyn AnalysisPort>>) -> AppState {
    let root = std::env::temp_dir().join(format!("fluid-analysis-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("workspace");
    let state = AppState::try_new_in(root).expect("state");
    let snapshot = plugin_registry::snapshot(Vec::new(), analyses, None);
    *state.inner.plugins.write().await = Arc::new(snapshot);
    state
}

#[tokio::test]
async fn the_structure_route_answers_what_the_registered_plugin_returns() {
    let app = crate::app(state("fake", vec![Arc::new(FakeStructure)]).await);
    let (status, body) = get_on(&app, "/api/structure/matrix").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["state"], "unsupported");
    assert_eq!(body["generation"], "fake:7");
    assert_eq!(body["modelLanguages"][0], "cobol");
    // The plugin offers no graph: the route reports it instead of falling back to a service.
    let (status, _) = get_on(&app, "/api/structure/graph").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_route_without_its_bound_analysis_is_a_typed_503() {
    let app = crate::app(state("none", Vec::new()).await);
    for path in ["/api/structure/graph", "/api/model/status"] {
        let (status, body) = get_on(&app, path).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{path}");
        assert_eq!(body["code"], "analysis_unbound", "{path}");
    }
}
