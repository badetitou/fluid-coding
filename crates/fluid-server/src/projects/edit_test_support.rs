use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode, header},
};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use tower::ServiceExt;

pub(crate) struct Sandbox(pub(crate) PathBuf);

impl Sandbox {
    pub(crate) fn new(tag: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let directory =
            std::env::temp_dir().join(format!("fluid-edit-{tag}-{nanos}-{}", std::process::id()));
        std::fs::create_dir_all(&directory).expect("temp workspace");
        Self(directory)
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub(crate) async fn call(
    router: &Router,
    method: Method,
    uri: &str,
    body: Value,
) -> (StatusCode, Value) {
    let payload = if body.is_null() {
        String::new()
    } else {
        body.to_string()
    };
    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .method(method)
                .uri(uri)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(payload))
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

pub(crate) fn proposal(path: &str, old: &str, new: &str) -> Value {
    let mut old_lines = Vec::new();
    if !old.is_empty() {
        old_lines.push(old);
    }
    let old_start = if old.is_empty() { 1 } else { 2 };
    json!({
        "id": "",
        "taskKey": "local:12",
        "summary": "Rename a line",
        "files": [{
            "path": path,
            "hunks": [{ "oldStart": old_start, "oldLines": old_lines, "newLines": [new] }],
        }],
    })
}

pub(crate) fn write_project(workspace: &Path, repos: Value, active_repo: &str) {
    let directory = workspace.join(".fluid-coding");
    std::fs::create_dir_all(&directory).expect("config directory");
    let manifest = json!({
        "version": 1,
        "id": "multi",
        "name": "Multi-repo project",
        "repos": repos,
        "activeRepo": active_repo,
    });
    std::fs::write(directory.join("project.json"), manifest.to_string()).expect("project.json");
}
