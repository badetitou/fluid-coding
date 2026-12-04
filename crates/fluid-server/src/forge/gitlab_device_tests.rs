use super::*;
use crate::forge::ForgeService;
use axum::{
    Json, Router,
    routing::{get, post},
};
use serde_json::{Value, json};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

#[derive(Clone)]
struct FakeGitLab {
    polls: Arc<AtomicUsize>,
}

async fn authorize() -> Json<Value> {
    Json(
        json!({ "device_code": "secret-device", "user_code": "ABCD1234",
        "verification_uri": "https://gitlab.com/oauth/device", "expires_in": 300, "interval": 1 }),
    )
}
async fn refused_authorize() -> (axum::http::StatusCode, Json<Value>) {
    (
        axum::http::StatusCode::BAD_REQUEST,
        Json(json!({ "error": "access_denied", "error_description": "denied" })),
    )
}
async fn token(axum::extract::State(fake): axum::extract::State<FakeGitLab>) -> Json<Value> {
    if fake.polls.fetch_add(1, Ordering::SeqCst) == 0 {
        Json(json!({ "error": "authorization_pending" }))
    } else {
        Json(json!({ "access_token": "gl-oauth-secret", "token_type": "Bearer" }))
    }
}
async fn user() -> Json<Value> {
    Json(json!({ "username": "alice" }))
}
async fn issues() -> Json<Value> {
    Json(json!([{ "iid": 3, "title": "Issue", "state": "opened",
    "created_at": "t", "updated_at": "u" }]))
}

async fn fake_gitlab() -> String {
    let app = Router::new()
        .route("/oauth/authorize_device", post(authorize))
        .route("/oauth/token", post(token))
        .route("/api/v4/user", get(user))
        .route("/api/v4/projects/{project}/issues", get(issues))
        .with_state(FakeGitLab {
            polls: Arc::new(AtomicUsize::new(0)),
        });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind fake GitLab");
    let address = listener.local_addr().expect("address");
    tokio::spawn(async move { axum::serve(listener, app).await });
    format!("http://{address}")
}

fn home() -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("fluid-gitlab-device-{nanos}"));
    std::fs::create_dir_all(&path).expect("home");
    path
}

#[tokio::test]
async fn device_flow_stores_account_and_reads_issues() {
    let base = fake_gitlab().await;
    let service = ForgeService::with_oauth(
        home(),
        None,
        Some(GitLabOAuth {
            client_id: "app".into(),
            instance_base: base.clone(),
            api_base: format!("{base}/api/v4"),
        }),
    );
    let start = service.start_gitlab_device().await.expect("start");
    assert_eq!(start.user_code, "ABCD1234");
    assert_eq!(
        service
            .poll_gitlab_device(&start.id)
            .await
            .expect("pending")
            .status,
        "pending"
    );
    let done = service.poll_gitlab_device(&start.id).await.expect("done");
    assert_eq!(done.account.expect("account").username, "alice");
    assert_eq!(
        service
            .gitlab_issues("group/project")
            .await
            .expect("issues")
            .len(),
        1
    );
}

#[tokio::test]
async fn sign_in_reports_a_build_without_a_client_id() {
    let service = ForgeService::with_oauth(home(), None, None);
    let error = service
        .start_gitlab_device()
        .await
        .expect_err("not configured");
    assert!(error.to_string().contains("not configured for this build"));
}

#[tokio::test]
async fn a_refused_device_grant_names_the_application_setting() {
    let app = Router::new().route("/oauth/authorize_device", post(refused_authorize));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind fake GitLab");
    let base = format!("http://{}", listener.local_addr().expect("address"));
    tokio::spawn(async move { axum::serve(listener, app).await });
    let service = ForgeService::with_oauth(
        home(),
        None,
        Some(GitLabOAuth {
            client_id: "app".into(),
            instance_base: base.clone(),
            api_base: format!("{base}/api/v4"),
        }),
    );
    let error = service.start_gitlab_device().await.expect_err("refused");
    assert!(error.to_string().contains("Device grant"));
}
