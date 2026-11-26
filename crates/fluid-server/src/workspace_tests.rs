//! Project activation replaces the whole derived workspace, not just the task board. A stale
//! snapshot would show another project's warnings, graph and cached analysis under the new name.

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode, header},
};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use tower::ServiceExt;

use crate::AppState;

fn sandbox() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let path = std::env::temp_dir().join(format!("fluid-workspace-{nanos}-{}", std::process::id()));
    fs::create_dir_all(&path).expect("sandbox");
    path
}

async fn call(router: &Router, method: Method, uri: &str, body: Value) -> (StatusCode, Value) {
    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .method(method)
                .uri(uri)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(body.to_string()))
                .expect("request"),
        )
        .await
        .expect("response");
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 1_000_000)
        .await
        .expect("body");
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn create_project(router: &Router, root: &Path, id: &str, class: &str) {
    fs::create_dir_all(root.join("src")).expect("src dir");
    fs::write(
        root.join("src/widget.ts"),
        format!("export class {class} {{}}\n"),
    )
    .expect("source");
    let (status, _) = call(
        router,
        Method::POST,
        "/api/projects",
        json!({
            "id": id,
            "name": id,
            "root": root.to_string_lossy(),
            "repos": [{ "key": "main", "path": "." }],
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}

async fn facts(router: &Router) -> (Value, Value, Value) {
    let (_, health) = call(router, Method::GET, "/api/health", Value::Null).await;
    let (_, graph) = call(router, Method::GET, "/api/graph", Value::Null).await;
    let (_, analysis) = call(router, Method::GET, "/api/model/analysis", Value::Null).await;
    (health, graph, analysis)
}

#[tokio::test]
async fn activating_a_project_replaces_graph_health_and_analysis() {
    let root = sandbox();
    let state = AppState::try_new_in(root.clone()).expect("state");
    let router = Router::new().nest("/api", crate::routes::api(state));
    create_project(&router, &root.join("atlas"), "atlas", "AtlasWidget").await;
    create_project(&router, &root.join("model"), "model", "ModelWidget").await;

    let (health, graph, analysis) = facts(&router).await;
    assert_eq!(health["projectId"], "model");
    assert_eq!(health["generation"], "real:model");
    assert!(graph.to_string().contains("ModelWidget"));
    assert!(!graph.to_string().contains("AtlasWidget"));
    assert_eq!(analysis["generation"], "real:model");
    assert!(analysis.to_string().contains("ModelWidget"));

    let (status, _) = call(
        &router,
        Method::POST,
        "/api/projects/atlas/activate",
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (health, graph, analysis) = facts(&router).await;
    assert_eq!(health["projectId"], "atlas");
    assert_eq!(health["generation"], "real:atlas");
    assert!(graph.to_string().contains("AtlasWidget"));
    assert!(!graph.to_string().contains("ModelWidget"));
    assert_eq!(analysis["generation"], "real:atlas");
    assert!(analysis.to_string().contains("AtlasWidget"));
    assert!(!analysis.to_string().contains("ModelWidget"));

    fs::remove_dir_all(root).expect("cleanup");
}
