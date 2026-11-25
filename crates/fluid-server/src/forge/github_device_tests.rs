use super::*;
use axum::{
    Json, Router,
    extract::State as AxumState,
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use fluid_core::{ForgeAuthMethod, ForgeKind};
use serde_json::{Value, json};
use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

#[derive(Clone)]
struct FakeGitHub {
    polls: Arc<AtomicUsize>,
}
async fn device_code() -> Json<Value> {
    Json(json!({ "device_code": "dc-secret",
    "user_code": "ABCD-1234", "verification_uri": "https://github.com/login/device",
    "expires_in": 900, "interval": 1 }))
}
async fn access_token(AxumState(fake): AxumState<FakeGitHub>) -> Json<Value> {
    if fake.polls.fetch_add(1, Ordering::SeqCst) == 0 {
        Json(json!({ "error": "authorization_pending" }))
    } else {
        Json(json!({ "access_token": "gho_test_secret", "token_type": "bearer" }))
    }
}
async fn user() -> Json<Value> {
    Json(json!({ "login": "alice" }))
}
async fn rejected_user() -> (axum::http::StatusCode, Json<Value>) {
    (
        axum::http::StatusCode::UNAUTHORIZED,
        Json(json!({ "message": "Bad credentials" })),
    )
}

#[derive(Clone)]
struct UserAgentProbe {
    seen: Arc<Mutex<Option<String>>>,
}

async fn user_agent_user(
    AxumState(probe): AxumState<UserAgentProbe>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let agent = headers
        .get("user-agent")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_string();
    *probe
        .seen
        .lock()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)? = Some(agent.clone());
    if agent.starts_with("fluid-coding/") {
        Ok(Json(json!({ "login": "alice" })))
    } else {
        Err(StatusCode::FORBIDDEN)
    }
}
async fn issues() -> Json<Value> {
    Json(json!([
        { "number": 7, "title": "Fix it", "state": "open", "created_at": "t", "updated_at": "t" },
        { "number": 8, "title": "A pull", "state": "open", "pull_request": {}, "created_at": "t", "updated_at": "t" }
    ]))
}

async fn serve_fake_github() -> String {
    let app = Router::new()
        .route("/login/device/code", post(device_code))
        .route("/login/oauth/access_token", post(access_token))
        .route("/api/v3/user", get(user))
        .route("/api/v3/repos/{owner}/{repo}/issues", get(issues))
        .with_state(FakeGitHub {
            polls: Arc::new(AtomicUsize::new(0)),
        });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind fake GitHub");
    let address = listener.local_addr().expect("fake GitHub address");
    tokio::spawn(async move { axum::serve(listener, app).await });
    format!("http://{address}")
}
fn temp_home(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("fluid-device-{tag}-{nanos}"));
    std::fs::create_dir_all(&path).expect("temp home");
    path
}

#[tokio::test]
async fn device_flow_stores_the_token_and_never_returns_it() {
    let base = serve_fake_github().await;
    let service = ForgeService::with_github(
        temp_home("flow"),
        Some(GitHubOAuth {
            client_id: "test-app".into(),
            device_base: base.clone(),
            api_base: Some(format!("{base}/api/v3")),
        }),
    );
    let start = service.start_github_device().await.expect("start");
    assert_eq!(start.user_code, "ABCD-1234");
    assert!(
        !serde_json::to_string(&start)
            .expect("json")
            .contains("dc-secret")
    );
    assert_eq!(
        service
            .poll_github_device(&start.id)
            .await
            .expect("pending")
            .status,
        "pending"
    );
    let done = service.poll_github_device(&start.id).await.expect("done");
    assert!(
        !serde_json::to_string(&done)
            .expect("json")
            .contains("gho_test_secret")
    );
    let account = done.account.expect("account");
    assert_eq!(account.username, "alice");
    assert_eq!(account.auth_method, ForgeAuthMethod::OAuthDevice);
    assert_eq!(service.github_issues("a/b").await.expect("issues").len(), 2);
    assert!(service.has_account(ForgeKind::GitHub).await);
}

#[tokio::test]
async fn unknown_handles_are_rejected() {
    let service = ForgeService::with_github(
        temp_home("unknown"),
        Some(GitHubOAuth {
            client_id: "test-app".into(),
            device_base: "http://127.0.0.1:9".into(),
            api_base: None,
        }),
    );
    let error = service
        .poll_github_device("no-such-handle")
        .await
        .expect_err("unknown handle");
    assert!(error.to_string().contains("unknown sign-in handle"));
}

#[tokio::test]
async fn sign_in_reports_a_build_without_a_client_id() {
    let service = ForgeService::with_github(temp_home("unconfigured"), None);
    let error = service
        .start_github_device()
        .await
        .expect_err("not configured");
    assert!(error.to_string().contains("not configured for this build"));
}

#[tokio::test]
async fn a_rejected_account_read_reports_status_without_the_token() {
    let app = Router::new().route("/api/v3/user", get(rejected_user));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind fake GitHub");
    let base = format!("http://{}", listener.local_addr().expect("address"));
    tokio::spawn(async move { axum::serve(listener, app).await });
    let oauth = GitHubOAuth {
        client_id: "test-app".into(),
        device_base: "http://127.0.0.1:9".into(),
        api_base: Some(format!("{base}/api/v3")),
    };
    let service = ForgeService::with_github(temp_home("rejected"), Some(oauth.clone()));
    let token = "gho_token_must_not_leak";
    let error = service
        .store_github_account(&oauth, token)
        .await
        .expect_err("rejected");
    let message = error.to_string();
    assert!(message.contains("HTTP 401"));
    assert!(message.contains("Bad credentials"));
    assert!(!message.contains(token));
}

#[tokio::test]
async fn github_requests_identify_the_app_with_a_user_agent() {
    let seen = Arc::new(Mutex::new(None));
    let app = Router::new()
        .route("/api/v3/user", get(user_agent_user))
        .with_state(UserAgentProbe { seen: seen.clone() });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind fake GitHub");
    let base = format!("http://{}", listener.local_addr().expect("address"));
    tokio::spawn(async move { axum::serve(listener, app).await });
    let oauth = GitHubOAuth {
        client_id: "test-app".into(),
        device_base: "http://127.0.0.1:9".into(),
        api_base: Some(format!("{base}/api/v3")),
    };
    let service = ForgeService::with_github(temp_home("user-agent"), Some(oauth.clone()));
    let account = service
        .store_github_account(&oauth, "gho_test_secret")
        .await
        .expect("account read with a User-Agent");
    assert_eq!(account.username, "alice");
    assert!(
        seen.lock()
            .expect("probe lock")
            .as_deref()
            .is_some_and(|agent| agent.starts_with("fluid-coding/"))
    );
}
