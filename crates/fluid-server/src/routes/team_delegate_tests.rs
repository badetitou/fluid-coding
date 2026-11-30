use std::time::Duration;

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use fluid_core::{Team, TeamMember, TrustMode};
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::{
    AppState,
    agents::team::{self, NewTeamRun, credentials_for, register},
    settings,
};

fn member(id: &str, provider: &str) -> TeamMember {
    TeamMember {
        id: id.into(),
        role: format!("{id} role"),
        provider_id: provider.into(),
        model: None,
        instructions: Some("Be brief.".into()),
    }
}

fn state(name: &str, member_command: &str) -> AppState {
    let dir = std::env::temp_dir().join(format!("fluid-delegate-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let state = AppState::try_new_in(dir).expect("state");
    let mut saved = settings::read(&state.inner.settings_path);
    saved
        .commands
        .insert("claude".into(), member_command.to_string());
    if let Some(parent) = state.inner.settings_path.parent() {
        std::fs::create_dir_all(parent).expect("settings dir");
    }
    settings::write(&state.inner.settings_path, &saved).expect("settings");
    state
}

fn register_run(conversation: &str) -> team::RunGuard {
    register_with_model(conversation, None)
}

fn register_with_model(conversation: &str, model: Option<&str>) -> team::RunGuard {
    let mut builder = member("builder", "claude-code");
    builder.model = model.map(str::to_string);
    register(NewTeamRun {
        team: Team {
            id: "core".into(),
            name: "Core".into(),
            members: vec![member("planner", "opencode"), builder],
            lead: None,
        },
        workdir: None,
        trust: TrustMode::Propose,
        conversation_id: Some(conversation.into()),
        task_key: "local:1".into(),
        progress: None,
        server_url: "http://127.0.0.1:4200".into(),
        claim_wait: Duration::from_millis(50),
    })
    .expect("run")
}

async fn post(app: &Router, run: &str, token: Option<&str>, body: &str) -> (StatusCode, Value) {
    let mut request = Request::post(format!("/api/runs/{run}/delegate"))
        .header(header::CONTENT_TYPE, "application/json");
    if let Some(token) = token {
        request = request.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let response = app
        .clone()
        .oneshot(request.body(Body::from(body.to_string())).expect("request"))
        .await
        .expect("response");
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 1_000_000)
        .await
        .expect("body");
    (status, serde_json::from_slice(&bytes).expect("json"))
}

fn error_code(body: &Value) -> &str {
    body["error"]["code"].as_str().expect("typed error code")
}

#[tokio::test]
async fn a_wrong_or_missing_token_is_401_and_an_unknown_run_is_404() {
    let app = crate::app(state("auth", "true"));
    let guard = register_run("conv-delegate-auth");
    let (run, token) = credentials_for("conv-delegate-auth").expect("credentials");
    let ok_body = r#"{"member":"builder","task":"x"}"#;
    for presented in [None, Some("wrong"), Some(&token[..63])] {
        let (status, body) = post(&app, &run, presented, ok_body).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{presented:?}");
        assert_eq!(error_code(&body), "unauthorized");
        assert!(body["error"]["message"].is_string());
    }
    let (status, body) = post(&app, "team-nope", Some(&token), ok_body).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(error_code(&body), "unknown_run");
    drop(guard);
    let (status, _) = post(&app, &run, Some(&token), ok_body).await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "a settled run cannot delegate"
    );
}

#[tokio::test]
async fn a_bad_delegation_is_a_typed_4xx_and_the_run_stays_usable() {
    let app = crate::app(state("typed", "true"));
    let guard = register_run("conv-delegate-typed");
    let (run, token) = credentials_for("conv-delegate-typed").expect("credentials");
    let cases = [
        (r#"{"member":"ghost","task":"x"}"#, "unknown_member"),
        (r#"{"member":"builder","task":"  "}"#, "empty_task"),
        // The lead is the first member: it cannot delegate to itself.
        (r#"{"member":"planner","task":"x"}"#, "lead_is_member"),
    ];
    for (body, code) in cases {
        let (status, answer) = post(&app, &run, Some(&token), body).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        assert_eq!(error_code(&answer), code);
    }
    let (status, answer) = post(&app, &run, Some(&token), "not json").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(error_code(&answer), "invalid_request");
    assert!(team::lookup(&run).is_some(), "no error ends the run");
    drop(guard);
}

#[tokio::test]
async fn a_member_with_no_usable_provider_is_a_typed_error() {
    let app = crate::app(state("provider", "true"));
    let guard = register_with_model("conv-delegate-provider", Some("a; b"));
    let (run, token) = credentials_for("conv-delegate-provider").expect("credentials");
    let (status, answer) = post(
        &app,
        &run,
        Some(&token),
        r#"{"member":"builder","task":"x"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(error_code(&answer), "provider_unavailable");
    drop(guard);
}

#[tokio::test]
async fn a_delegation_returns_the_members_final_answer() {
    let python = std::process::Command::new("python3")
        .arg("--version")
        .output();
    if python.is_err() {
        return;
    }
    let command = format!(
        "python3 {}/fixtures/acp/fake_agent.py full",
        env!("CARGO_MANIFEST_DIR")
    );
    let app = crate::app(state("answer", &command));
    let guard = register_run("conv-delegate-answer");
    let (run, token) = credentials_for("conv-delegate-answer").expect("credentials");
    let (status, answer) = post(
        &app,
        &run,
        Some(&token),
        r#"{"member":"builder","task":"Fix it"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(answer, json!({ "answer": "all done" }));
    drop(guard);
}

#[tokio::test]
async fn a_stopped_run_refuses_new_members() {
    let app = crate::app(state("stopped", "true"));
    let guard = register_run("conv-delegate-stopped");
    let (run, token) = credentials_for("conv-delegate-stopped").expect("credentials");
    team::stop_children("conv-delegate-stopped");
    let (status, answer) = post(
        &app,
        &run,
        Some(&token),
        r#"{"member":"builder","task":"x"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(error_code(&answer), "run_stopped");
    drop(guard);
}
