use std::{
    fs,
    path::PathBuf,
    sync::OnceLock,
    time::{SystemTime, UNIX_EPOCH},
};

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode, header},
};
use serde_json::Value;
use tower::ServiceExt;

use crate::AppState;

/// Route tests must not read `FLUID_*` overrides: setup tests deliberately change those in parallel.
pub(crate) fn workspace() -> PathBuf {
    static WORKSPACE: OnceLock<PathBuf> = OnceLock::new();
    WORKSPACE
        .get_or_init(|| {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            let path =
                std::env::temp_dir().join(format!("fluid-routes-{nanos}-{}", std::process::id()));
            fs::create_dir_all(&path).expect("test workspace");
            path
        })
        .clone()
}

pub(crate) fn state() -> AppState {
    AppState::try_new_in(workspace()).expect("valid demo fixture")
}

pub(crate) fn app() -> Router {
    let state = AppState::try_new_in(workspace()).expect("valid demo fixture");
    crate::app(state)
}

/// A router over an existing state, so a test can use the router and the state together.
pub(crate) fn app_for(state: &AppState) -> Router {
    crate::app(state.clone())
}

pub(crate) async fn get(uri: &str) -> (StatusCode, Value) {
    get_on(&app(), uri).await
}

pub(crate) async fn get_on(app: &Router, uri: &str) -> (StatusCode, Value) {
    let response = app
        .clone()
        .oneshot(Request::get(uri).body(Body::empty()).expect("request"))
        .await
        .expect("response");
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 1_000_000)
        .await
        .expect("body");
    (status, serde_json::from_slice(&bytes).expect("json"))
}

pub(crate) async fn write_on(
    app: &Router,
    method: Method,
    uri: &str,
    body: Value,
) -> (StatusCode, Value) {
    let response = app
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
    (status, serde_json::from_slice(&bytes).expect("json"))
}
