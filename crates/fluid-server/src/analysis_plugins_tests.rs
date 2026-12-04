//! The structure and model routes go through the registry's Analysis plugins, not the services.

use std::{
    fs,
    sync::{Arc, Mutex},
};

use axum::{http::StatusCode, response::IntoResponse};
use fluid_core::{
    AnalysisError, AnalysisFuture, AnalysisOutput, AnalysisPort, AnalysisRequest, PluginManifest,
    StructureImpactResponse, StructureMatrixResponse, StructureState, analysis_result as result,
};

use crate::{AppState, error::ApiError, plugin_registry, routes::test_support::get_on};

/// Answers `structure.matrix` with a fixed `unsupported` header, and `structure.impact` while
/// recording the base it was asked about; offers nothing else.
#[derive(Default)]
struct FakeStructure {
    bases: Arc<Mutex<Vec<Option<String>>>>,
}

impl AnalysisPort for FakeStructure {
    fn manifest(&self) -> PluginManifest {
        fluid_index::structure_plugin_manifest()
    }

    fn results(&self) -> Vec<String> {
        vec![
            result::STRUCTURE_MATRIX.into(),
            result::STRUCTURE_IMPACT.into(),
        ]
    }

    fn run<'a>(&'a self, request: AnalysisRequest) -> AnalysisFuture<'a> {
        Box::pin(async move {
            if request.result == result::STRUCTURE_IMPACT {
                if let Ok(mut bases) = self.bases.lock() {
                    bases.push(request.base.clone());
                }
                let header = fluid_index::structure_header(
                    StructureState::Indexing,
                    "fake:8",
                    Vec::new(),
                    None,
                );
                return Ok(AnalysisOutput::StructureImpact(Box::new(
                    StructureImpactResponse {
                        header,
                        impact: None,
                    },
                )));
            }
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
    let snapshot = plugin_registry::snapshot(
        Vec::new(),
        analyses,
        plugin_registry::builtin_workspaces(),
        None,
    );
    *state.inner.plugins.write().await = Arc::new(snapshot);
    state
}

#[tokio::test]
async fn the_structure_route_answers_what_the_registered_plugin_returns() {
    let app = crate::app(state("fake", vec![Arc::new(FakeStructure::default())]).await);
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
async fn the_impact_route_hands_the_review_base_to_the_plugin() {
    let fake = FakeStructure::default();
    let bases = fake.bases.clone();
    let state = state("impact", vec![Arc::new(fake)]).await;
    let app = crate::app(state.clone());
    let (status, _) = get_on(&app, "/api/structure/impact").await;
    assert_eq!(status, StatusCode::OK);
    *state.inner.review.write().await = Some(crate::review::ReviewTarget {
        branch: "1-task".into(),
        path: std::env::temp_dir(),
        base: "main".into(),
    });
    let (status, body) = get_on(&app, "/api/structure/impact").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["generation"], "fake:8");
    let seen = bases.lock().expect("bases").clone();
    assert_eq!(seen, [None, Some("main".to_string())]);
}

#[tokio::test]
async fn every_analysis_error_maps_to_its_status_and_code() {
    let cases = [
        (
            AnalysisError::UnknownResult {
                plugin: "p".into(),
                result: "p.x".into(),
            },
            StatusCode::NOT_FOUND,
            None,
        ),
        (
            AnalysisError::Unsupported {
                plugin: "p".into(),
                operation: "refresh".into(),
            },
            StatusCode::UNPROCESSABLE_ENTITY,
            None,
        ),
        (
            AnalysisError::NotReady {
                message: "indexing".into(),
            },
            StatusCode::CONFLICT,
            None,
        ),
        (
            AnalysisError::Unavailable {
                code: "model_failed",
                message: "boom".into(),
            },
            StatusCode::SERVICE_UNAVAILABLE,
            Some("model_failed"),
        ),
        (
            AnalysisError::Internal {
                code: Some("model_analysis_failed"),
                message: "stopped".into(),
            },
            StatusCode::INTERNAL_SERVER_ERROR,
            Some("model_analysis_failed"),
        ),
        (
            AnalysisError::Internal {
                code: None,
                message: "stopped".into(),
            },
            StatusCode::INTERNAL_SERVER_ERROR,
            None,
        ),
    ];
    for (error, status, code) in cases {
        let label = format!("{error:?}");
        let response = ApiError::from(error).into_response();
        assert_eq!(response.status(), status, "{label}");
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("body");
        let body: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
        match code {
            Some(code) => assert_eq!(body["code"], code, "{label}"),
            None => assert!(body.get("code").is_none(), "{label}: {body}"),
        }
    }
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
