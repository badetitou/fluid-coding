//! Intake and review-comment runs declare the registry's tool servers, like task start (ADR-0064).

use std::{fs, path::Path};

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::{
    AppState,
    routes::{
        tasks::tests::{settled_session, start_work_workspace},
        test_support::write_on,
    },
};

pub(super) fn install_tools(root: &Path, command: &str) {
    let dir = root.join(".fluid/plugins/docs");
    fs::create_dir_all(&dir).expect("plugin dir");
    let manifest = json!({
        "id": "docs", "label": "Docs", "kind": "tools", "version": "1.0.0", "runtime": "process",
        "config": { "name": "docs-server", "command": command, "args": ["--stdio"] }
    });
    fs::write(dir.join("plugin.json"), manifest.to_string()).expect("manifest");
}

/// Makes the default agent echo the MCP servers its `session/new` declared.
pub(super) fn echo_servers(root: &Path) {
    let settings = crate::settings::GeneralSettings {
        default_agent: Some("opencode".into()),
        commands: [(
            "opencode".to_string(),
            crate::agents::scripted_agent_command("mcp"),
        )]
        .into(),
        ..Default::default()
    };
    crate::settings::write(
        &crate::settings::settings_path_in(&root.join(".fluid-home")),
        &settings,
    )
    .expect("settings");
}

/// The scripted ACP agent needs python3: a machine without it fails these tests loudly instead of
/// passing without checking anything.
pub(super) fn python3() -> String {
    crate::process_path::find_program("python3")
        .map(|path| path.to_string_lossy().into_owned())
        .expect("python3 is required to run the scripted ACP agent in these tests")
}

pub(super) fn declared(messages: &[String]) -> Vec<Value> {
    serde_json::from_str(&messages[0]).expect("servers json")
}

fn intake_body() -> Value {
    json!({ "messages": [{ "role": "user", "content": "Add export" }] })
}

#[tokio::test]
async fn an_intake_run_declares_the_bound_tool_servers() {
    let path = start_work_workspace();
    install_tools(&path, &python3());
    echo_servers(&path);
    let state = AppState::try_new_in(path.clone()).expect("state");
    let app = crate::app(state.clone());
    let (status, started) = write_on(&app, Method::POST, "/api/tasks/intake", intake_body()).await;
    assert_eq!(status, StatusCode::OK, "{started}");
    let session = settled_session(&state, started["conversationId"].as_str().expect("id")).await;
    let servers = declared(&session.turns[0].messages);
    assert_eq!(servers.len(), 1, "{servers:?}");
    assert_eq!(servers[0]["name"], "docs-server");
    fs::remove_dir_all(path).expect("cleanup");
}

#[tokio::test]
async fn an_intake_run_is_refused_when_a_tool_server_program_is_missing() {
    let path = start_work_workspace();
    install_tools(&path, "no-such-tool-server-program");
    echo_servers(&path);
    let state = AppState::try_new_in(path.clone()).expect("state");
    let app = crate::app(state.clone());
    let (status, body) = write_on(&app, Method::POST, "/api/tasks/intake", intake_body()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert!(
        body["error"].as_str().is_some_and(|m| m.contains("docs")),
        "{body}"
    );
    fs::remove_dir_all(path).expect("cleanup");
}

#[tokio::test]
async fn a_comment_run_declares_the_tool_servers_and_a_missing_program_refuses_it() {
    let path = start_work_workspace();
    install_tools(&path, &python3());
    let state = AppState::try_new_in(path.clone()).expect("state");
    let app = crate::app(state.clone());
    let (status, started) =
        write_on(&app, Method::POST, "/api/tasks/local%3A1/start", json!({})).await;
    assert_eq!(status, StatusCode::OK, "{started}");
    settled_session(&state, started["conversationId"].as_str().expect("id")).await;

    echo_servers(&path);
    let comment = json!({ "comment": "Rename it." });
    let (status, sent) = write_on(
        &app,
        Method::POST,
        "/api/tasks/local%3A1/comment",
        comment.clone(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{sent}");
    let session = settled_session(&state, sent["conversationId"].as_str().expect("id")).await;
    assert_eq!(
        declared(&session.turns[0].messages)[0]["name"],
        "docs-server"
    );

    // A program that vanished refuses the comment before the task leaves review.
    install_tools(&path, "no-such-tool-server-program");
    crate::plugin_registry::reload_active(&state).await;
    let (status, body) =
        write_on(&app, Method::POST, "/api/tasks/local%3A1/comment", comment).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert!(
        body["error"].as_str().is_some_and(|m| m.contains("docs")),
        "{body}"
    );
    fs::remove_dir_all(path).expect("cleanup");
}
