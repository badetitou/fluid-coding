//! Project activation replaces the whole derived workspace, not just the task board. A stale
//! snapshot would show another project's warnings and generation under the new name.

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

async fn health(router: &Router) -> Value {
    call(router, Method::GET, "/api/health", Value::Null)
        .await
        .1
}

#[tokio::test]
async fn activating_a_project_replaces_the_workspace_snapshot() {
    let root = sandbox();
    let state = AppState::try_new_in(root.clone()).expect("state");
    let router = Router::new().nest("/api", crate::routes::api(state));
    create_project(&router, &root.join("atlas"), "atlas", "AtlasWidget").await;
    create_project(&router, &root.join("model"), "model", "ModelWidget").await;

    let health_now = health(&router).await;
    assert_eq!(health_now["projectId"], "model");
    assert_eq!(health_now["generation"], "real:model");

    let (status, _) = call(
        &router,
        Method::POST,
        "/api/projects/atlas/activate",
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let health_now = health(&router).await;
    assert_eq!(health_now["projectId"], "atlas");
    assert_eq!(health_now["generation"], "real:atlas");

    fs::remove_dir_all(root).expect("cleanup");
}
