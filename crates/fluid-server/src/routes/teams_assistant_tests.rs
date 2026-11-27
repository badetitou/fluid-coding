use axum::http::StatusCode;
use serde_json::json;

use super::teams_assistant::{AssistRequest, run};
use crate::agents::FakeAgent;

fn request(last: &str) -> AssistRequest {
    serde_json::from_value(json!({
        "messages": [{ "role": "user", "content": last }],
        "teams": { "teams": [] }
    }))
    .expect("request")
}

async fn status_and_message(last: &str) -> (StatusCode, String) {
    let error = run(&FakeAgent, request(last))
        .await
        .expect_err("expected an error");
    let response = axum::response::IntoResponse::into_response(error);
    let status = response.status();
    let body = axum::body::to_bytes(response.into_body(), 1 << 16)
        .await
        .expect("body");
    (status, String::from_utf8_lossy(&body).into_owned())
}

#[tokio::test]
async fn a_valid_proposal_is_returned_normalized() {
    let reply = json!({ "reply": " Here is a team. ", "proposal": { "teams": [{
        "id": "core", "name": "Core", "members": [
            { "id": "a", "role": "dev", "providerId": "claude-code", "model": "  " }
        ] }] } });
    let result = run(&FakeAgent, request(&reply.to_string()))
        .await
        .expect("proposal");
    assert_eq!(result.reply, "Here is a team.");
    let proposal = result.proposal.expect("proposal present");
    assert_eq!(proposal.teams[0].members[0].provider_id, "claude-code");
    assert_eq!(proposal.teams[0].members[0].model, None);
}

#[tokio::test]
async fn an_unknown_provider_is_a_422_naming_it_and_the_known_list() {
    let reply = json!({ "reply": "x", "proposal": { "teams": [{
        "id": "core", "name": "Core", "members": [
            { "id": "a", "role": "dev", "providerId": "gpt-9" }
        ] }] } });
    let (status, body) = status_and_message(&reply.to_string()).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        body.contains("gpt-9") && body.contains("opencode"),
        "{body}"
    );
}

#[tokio::test]
async fn an_agent_error_is_a_502() {
    let (status, body) = status_and_message("fail").await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    assert!(body.contains("scripted failure"), "{body}");
}

#[tokio::test]
async fn a_plain_reply_has_no_proposal() {
    let result = run(&FakeAgent, request("Which roles do you need?"))
        .await
        .expect("plain");
    assert_eq!(result.reply, "Which roles do you need?");
    assert!(result.proposal.is_none());
}

#[tokio::test]
async fn a_null_proposal_keeps_the_reply_only() {
    let result = run(&FakeAgent, request(r#"{"reply":"More?","proposal":null}"#))
        .await
        .expect("question");
    assert_eq!(result.reply, "More?");
    assert!(result.proposal.is_none());
}

#[tokio::test]
async fn the_route_never_writes_the_teams_file() {
    use crate::{AppState, routes::test_support::write_on};
    let root = std::env::temp_dir().join(format!("fluid-teams-assist-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join(".fluid-coding")).expect("config");
    std::fs::write(
        root.join(".fluid-coding/project.json"),
        r#"{"version":1,"id":"copy","name":"Copy","repos":[{"key":"app","path":"."}]}"#,
    )
    .expect("manifest");
    let app = crate::app(AppState::try_new_in(root.clone()).expect("state"));
    let body = json!({ "messages": [] });
    let (status, _) = write_on(&app, axum::http::Method::POST, "/api/teams/assistant", body).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(!root.join(".fluid/teams.json").exists());
}

#[tokio::test]
async fn the_shared_fixtures_match_the_rust_structs() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/contracts");
    let text = std::fs::read_to_string(dir.join("teams-assistant-request.json")).expect("request");
    let parsed: AssistRequest = serde_json::from_str(&text).expect("request parses");
    assert_eq!(parsed.messages.len(), 1);
    let reply = std::fs::read_to_string(dir.join("teams-assistant-reply.json")).expect("reply");
    let single_line =
        serde_json::to_string(&serde_json::from_str::<serde_json::Value>(&reply).expect("json"))
            .expect("line");
    let result = run(&FakeAgent, request(&single_line)).await.expect("valid");
    let expected: serde_json::Value = serde_json::from_str(&reply).expect("json");
    assert_eq!(serde_json::to_value(&result).expect("value"), expected);
}

#[tokio::test]
async fn blank_transcripts_are_rejected_before_the_agent_runs() {
    let blank: AssistRequest = serde_json::from_value(json!({ "messages": [] })).expect("request");
    assert!(run(&FakeAgent, blank).await.is_err());
}
