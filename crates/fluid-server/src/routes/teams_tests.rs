use std::{fs, path::PathBuf};

use axum::http::{Method, StatusCode};
use serde_json::json;

use crate::{
    AppState,
    routes::test_support::{get_on, write_on},
};

fn project(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("fluid-teams-api-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join(".fluid-coding")).expect("config");
    fs::write(
        root.join(".fluid-coding/project.json"),
        r#"{"version":1,"id":"copy","name":"Copy","repos":[{"key":"app","path":"."}]}"#,
    )
    .expect("manifest");
    root
}

fn body(provider: &str) -> serde_json::Value {
    json!({ "teams": [{ "id": "core", "name": "Core", "members": [
        { "id": "a", "role": "dev", "providerId": provider },
        { "id": "b", "role": "reviewer", "providerId": "opencode", "model": "m" }
    ] }] })
}

#[tokio::test]
async fn teams_are_empty_then_saved_and_reloaded_after_restart() {
    let root = project("save");
    let app = crate::app(AppState::try_new_in(root.clone()).expect("state"));
    let (status, empty) = get_on(&app, "/api/teams").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(empty, json!({ "teams": [] }));
    let (status, _) = write_on(&app, Method::PUT, "/api/teams", body("claude-code")).await;
    assert_eq!(status, StatusCode::OK);
    assert!(root.join(".fluid/teams.json").is_file());
    let restarted = crate::app(AppState::try_new_in(root).expect("state"));
    let (_, loaded) = get_on(&restarted, "/api/teams").await;
    assert_eq!(loaded, body("claude-code"));
}

#[tokio::test]
async fn unknown_provider_is_422_with_the_known_list() {
    let app = crate::app(AppState::try_new_in(project("422")).expect("state"));
    let (status, error) = write_on(&app, Method::PUT, "/api/teams", body("gpt-9")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let message = error["error"].as_str().expect("message");
    assert!(
        message.contains("gpt-9") && message.contains("opencode"),
        "{message}"
    );
}

#[tokio::test]
async fn hand_edited_unknown_provider_is_a_server_error_naming_the_file() {
    let root = project("edited");
    fs::create_dir_all(root.join(".fluid")).expect("dir");
    fs::write(
        root.join(".fluid/teams.json"),
        r#"{"teams":[{"id":"t","name":"T","members":[{"id":"a","role":"dev","providerId":"gpt-9"}]}]}"#,
    )
    .expect("file");
    let app = crate::app(AppState::try_new_in(root).expect("state"));
    let (status, error) = get_on(&app, "/api/teams").await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    let message = error["error"].as_str().expect("message");
    assert!(
        message.contains("teams.json") && message.contains("gpt-9"),
        "{message}"
    );
}

#[tokio::test]
async fn blank_model_is_not_stored() {
    let app = crate::app(AppState::try_new_in(project("blank")).expect("state"));
    let mut blank = body("claude-code");
    blank["teams"][0]["members"][0]["model"] = json!("  ");
    let (status, _) = write_on(&app, Method::PUT, "/api/teams", blank).await;
    assert_eq!(status, StatusCode::OK);
    let (_, loaded) = get_on(&app, "/api/teams").await;
    assert!(loaded["teams"][0]["members"][0].get("model").is_none());
}

#[tokio::test]
async fn malformed_file_is_a_server_error_naming_the_path() {
    let root = project("bad");
    fs::create_dir_all(root.join(".fluid")).expect("dir");
    fs::write(root.join(".fluid/teams.json"), "{ nope").expect("file");
    let app = crate::app(AppState::try_new_in(root).expect("state"));
    let (status, error) = get_on(&app, "/api/teams").await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(
        error["error"]
            .as_str()
            .expect("message")
            .contains("teams.json")
    );
}

#[tokio::test]
async fn a_run_names_a_saved_team_and_an_unknown_one_is_a_typed_error() {
    let root = project("resolve");
    let app = crate::app(AppState::try_new_in(root.clone()).expect("state"));
    let mut saved = body("claude-code");
    saved["teams"][0]["lead"] = json!("b");
    let (status, _) = write_on(&app, Method::PUT, "/api/teams", saved).await;
    assert_eq!(status, StatusCode::OK);
    let state = AppState::try_new_in(root).expect("state");
    let team = crate::routes::teams::resolve_team(&state, "core")
        .await
        .expect("saved team");
    assert_eq!(team.lead.as_deref(), Some("b"));
    let missing = crate::routes::teams::resolve_team(&state, "ghost")
        .await
        .expect_err("unknown team");
    let (status, message) = crate::routes::test_support::error_parts(missing).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(message.contains("unknown team `ghost`"), "{message}");
    let request = json!({ "taskKey": "chat", "prompt": "go", "team": "ghost" });
    let (status, _) = write_on(&app, Method::POST, "/api/agents/fluid/run", request.clone()).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = write_on(&app, Method::POST, "/api/agents/fake/run", request).await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "only the Fluid Agent runs a team"
    );
}

#[tokio::test]
async fn a_lead_that_is_not_a_member_is_refused_when_saving() {
    let app = crate::app(AppState::try_new_in(project("lead-422")).expect("state"));
    let mut saved = body("claude-code");
    saved["teams"][0]["lead"] = json!("ghost");
    let (status, error) = write_on(&app, Method::PUT, "/api/teams", saved).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        error["error"]
            .as_str()
            .expect("message")
            .contains("lead `ghost`")
    );
}
