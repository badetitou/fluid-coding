//! `GET /api/model/analysis`: cycles, degrees, unused entities and entity-level propagation from
//! the canonical `model-analysis` engine (ADR-0033). Computed once per index generation; the
//! client renders it and never recomputes. `/api/impact` is not affected.

use axum::{Json, extract::State};
use fluid_index::{DEFAULT_MAX_DEPTH, ModelAnalysis, analyze_with_seeds};
use serde::Serialize;

use crate::{AppState, error::ApiError};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AnalysisResponse {
    generation: String,
    #[serde(flatten)]
    analysis: ModelAnalysis,
}

pub(crate) async fn analysis(
    State(state): State<AppState>,
) -> Result<Json<AnalysisResponse>, ApiError> {
    let workspace = state.workspace().await;
    let generation = workspace.generation.clone();
    let analysis = tokio::task::spawn_blocking(move || {
        workspace
            .analysis
            .get_or_init(|| {
                analyze_with_seeds(
                    &workspace.graph,
                    &workspace.changed_symbols,
                    DEFAULT_MAX_DEPTH,
                )
            })
            .clone()
    })
    .await
    .map_err(|error| ApiError::internal(format!("analysis task failed: {error}")))?;
    Ok(Json(AnalysisResponse {
        generation,
        analysis,
    }))
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        path::{Path, PathBuf},
    };

    use axum::{
        body::{Body, to_bytes},
        http::{Request, StatusCode},
    };
    use serde_json::Value;
    use tower::ServiceExt;

    use crate::AppState;

    const CYCLE: &str = "package demo;

public class Loop {
  public void ping() {
    pong();
  }
  public void pong() {
    ping();
  }
  public void lonely() {
  }
}
";

    fn workspace() -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("fluid-model-{nanos}-{}", std::process::id()));
        fs::create_dir_all(path.join("src")).expect("src");
        fs::create_dir_all(path.join(".fluid-coding")).expect("config");
        fs::write(
            path.join(".fluid-coding/project.json"),
            r#"{"version":1,"id":"model-fixture","name":"Model","repos":[{"key":"app","path":"."}]}"#,
        )
        .expect("manifest");
        fs::write(path.join("src/Loop.java"), CYCLE).expect("source");
        path
    }

    async fn get(path: &Path, uri: &str) -> (StatusCode, Value) {
        let state = AppState::try_new_in(path.to_path_buf()).expect("state");
        let response = crate::app(state)
            .oneshot(Request::get(uri).body(Body::empty()).expect("request"))
            .await
            .expect("response");
        let status = response.status();
        let bytes = to_bytes(response.into_body(), 4_000_000)
            .await
            .expect("body");
        (status, serde_json::from_slice(&bytes).expect("json"))
    }

    #[tokio::test]
    async fn serves_cycles_degrees_and_unused_for_a_real_workspace() {
        let path = workspace();
        let (status, body) = get(&path, "/api/model/analysis").await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["generation"], "real:model-fixture");
        let cycles = body["cycles"].as_array().expect("cycles");
        assert_eq!(cycles.len(), 1, "{body}");
        let keys: Vec<&str> = cycles[0]
            .as_array()
            .expect("component")
            .iter()
            .filter_map(Value::as_str)
            .collect();
        assert!(keys.iter().any(|k| k.ends_with("#Loop#ping")), "{keys:?}");
        assert!(keys.iter().any(|k| k.ends_with("#Loop#pong")), "{keys:?}");
        assert_eq!(body["cyclicEntities"], 2);
        assert_eq!(body["selfCallCount"], 0);
        assert!(body["propagation"].is_array());
        let degrees = body["degrees"].as_array().expect("degrees");
        assert!(degrees[0]["total"].as_u64().unwrap_or(0) >= 2, "{body}");
        let unused: Vec<&str> = body["unused"]
            .as_array()
            .expect("unused")
            .iter()
            .filter_map(|row| row["name"].as_str())
            .collect();
        assert_eq!(unused, vec!["lonely"], "{body}");
        assert_eq!(body["unusedCount"], 1);
        fs::remove_dir_all(path).expect("cleanup");
    }

    #[test]
    fn the_shared_fixture_round_trips_through_the_wire_types() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../../fixtures/contracts/model-analysis.json"
        ))
        .expect("fixture json");
        let analysis: fluid_index::ModelAnalysis =
            serde_json::from_value(fixture.clone()).expect("fixture matches ModelAnalysis");
        let response = super::AnalysisResponse {
            generation: fixture["generation"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
            analysis,
        };
        assert_eq!(serde_json::to_value(response).expect("serialize"), fixture);
    }

    #[tokio::test]
    async fn the_demo_workspace_answers_too() {
        let path = std::env::temp_dir().join(format!("fluid-model-demo-{}", std::process::id()));
        fs::create_dir_all(&path).expect("dir");
        let (status, body) = get(&path, "/api/model/analysis").await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert!(body["cycles"].is_array() && body["degrees"].is_array());
        fs::remove_dir_all(path).expect("cleanup");
    }
}
