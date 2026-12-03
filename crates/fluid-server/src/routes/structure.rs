//! `/api/structure/*`: Structure's matrix, graph and impact over the project Model (ADR-0063 R3).
//!
//! Every answer is 200 with a typed `state`: `indexing` while the Model builds, `unsupported` for a
//! language Structure cannot classify, `failed` with a `problem.code` otherwise.

use axum::{Json, extract::State};
use fluid_core::{StructureGraphResponse, StructureImpactResponse, StructureMatrixResponse};

use crate::{AppState, structure_service::review_base};

/// `GET /api/structure/matrix`.
pub(crate) async fn matrix(State(state): State<AppState>) -> Json<StructureMatrixResponse> {
    Json(state.inner.structure.matrix(&state.inner.model).await)
}

/// `GET /api/structure/graph`.
pub(crate) async fn graph(State(state): State<AppState>) -> Json<StructureGraphResponse> {
    Json(state.inner.structure.graph(&state.inner.model).await)
}

/// `GET /api/structure/impact`: the working tree against the review base (or `HEAD`).
pub(crate) async fn impact(State(state): State<AppState>) -> Json<StructureImpactResponse> {
    let base = review_base(&state).await;
    Json(state.inner.structure.impact(&state.inner.model, base).await)
}

#[cfg(test)]
mod tests {
    use crate::routes::test_support::get;
    use axum::http::StatusCode;
    use fluid_core::{
        StructureGraphResponse, StructureImpactResponse, StructureMatrixResponse, StructureState,
    };

    #[tokio::test]
    async fn without_a_project_every_route_answers_a_typed_failed_state() {
        for path in ["matrix", "graph", "impact"] {
            let (status, json) = get(&format!("/api/structure/{path}")).await;
            assert_eq!(status, StatusCode::OK, "{path}");
            assert_eq!(json["state"], "failed", "{path}");
            assert_eq!(json["problem"]["code"], "no_project", "{path}");
        }
    }

    #[test]
    fn responses_parse_the_shared_fixtures() {
        let matrix = include_str!("../../../../fixtures/contracts/structure-matrix.json");
        let graph = include_str!("../../../../fixtures/contracts/structure-graph.json");
        let impact = include_str!("../../../../fixtures/contracts/structure-impact.json");
        let matrix: StructureMatrixResponse = serde_json::from_str(matrix).expect("matrix");
        let graph: StructureGraphResponse = serde_json::from_str(graph).expect("graph");
        let impact: StructureImpactResponse = serde_json::from_str(impact).expect("impact");
        for state in [matrix.header.state, graph.header.state, impact.header.state] {
            assert_eq!(state, StructureState::Ready);
        }
    }
}
