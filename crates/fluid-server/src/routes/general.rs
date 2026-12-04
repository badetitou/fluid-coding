use axum::{Json, extract::State};
use serde_json::{Value, json};

use crate::AppState;

pub(crate) async fn health(State(state): State<AppState>) -> Json<Value> {
    let workspace = state.workspace().await;
    let projects = state.inner.projects.read().await;
    let active = projects.active();
    Json(json!({
        "status": "ok",
        "service": "fluid-server",
        "version": env!("CARGO_PKG_VERSION"),
        "contract": fluid_core::CONTRACT_VERSION,
        "projectId": active.as_ref().map(|project| &project.id),
        "activeRepo": active.as_ref().map(|project| &project.active_repo),
        "projectCount": projects.list().len(),
        "dataSource": workspace.data_source,
        "warnings": workspace.warnings,
        "generation": workspace.generation,
        "tasks": workspace.tasks.read().await.len(),
        "changedFiles": workspace.changed_files,
    }))
}

#[cfg(test)]
mod tests {
    use crate::routes::test_support::get;
    use axum::http::StatusCode;

    #[tokio::test]
    async fn health_reports_generation_and_counts() {
        let (status, json) = get("/api/health").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(json["status"], "ok");
        assert_eq!(json["service"], "fluid-server");
        assert!(
            json["version"]
                .as_str()
                .is_some_and(|version| !version.is_empty())
        );
        assert_eq!(json["contract"], fluid_core::CONTRACT_VERSION);
        assert_eq!(json["dataSource"], "demo");
        assert!(json["projectCount"].as_u64().is_some());
        assert!(json["tasks"].as_u64().is_some());
        assert!(json["changedFiles"].as_array().is_some());
    }
}
