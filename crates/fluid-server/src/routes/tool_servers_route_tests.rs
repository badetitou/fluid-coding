//! Every run entry point declares the registry's tool servers, and `GET /api/tool-servers` shows
//! what the next run will declare (ADR-0064). Intake and comment are in `task_tools_tests`.

use std::fs;

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use super::task_tools_tests::{declared, echo_servers, install_tools, python3};
use crate::{
    AppState,
    routes::{
        tasks::tests::{settled_session, start_work_workspace},
        test_support::{get_on, write_on},
    },
};

const MISSING: &str = "no-such-tool-server-program";

/// A project with an installed tool server whose program exists, and an agent that echoes servers.
fn workspace_with_tools() -> std::path::PathBuf {
    let path = start_work_workspace();
    install_tools(&path, &python3());
    echo_servers(&path);
    path
}

#[tokio::test]
async fn task_start_declares_the_tool_servers() {
    let path = workspace_with_tools();
    let state = AppState::try_new_in(path.clone()).expect("state");
    let app = crate::app(state.clone());
    let (status, started) =
        write_on(&app, Method::POST, "/api/tasks/local%3A1/start", json!({})).await;
    assert_eq!(status, StatusCode::OK, "{started}");
    let session = settled_session(&state, started["conversationId"].as_str().expect("id")).await;
    assert_eq!(
        declared(&session.turns[0].messages)[0]["name"],
        "docs-server"
    );
    fs::remove_dir_all(path).expect("cleanup");
}

#[tokio::test]
async fn task_start_is_refused_before_any_worktree_when_a_program_is_missing() {
    let path = start_work_workspace();
    install_tools(&path, MISSING);
    echo_servers(&path);
    let state = AppState::try_new_in(path.clone()).expect("state");
    let app = crate::app(state.clone());
    let (status, body) =
        write_on(&app, Method::POST, "/api/tasks/local%3A1/start", json!({})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert!(
        body["error"].as_str().is_some_and(|m| m.contains("docs")),
        "{body}"
    );
    assert!(!path.join(".fluid-coding/worktrees").exists());
    fs::remove_dir_all(path).expect("cleanup");
}

fn agent_body() -> Value {
    json!({ "taskKey": "chat", "prompt": "hello", "trust": "task" })
}

#[tokio::test]
async fn the_agent_run_route_declares_the_tool_servers() {
    let path = workspace_with_tools();
    let state = AppState::try_new_in(path.clone()).expect("state");
    let app = crate::app(state.clone());
    let (status, body) =
        write_on(&app, Method::POST, "/api/agents/opencode/run", agent_body()).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let messages: Vec<String> = serde_json::from_value(body["messages"].clone()).expect("messages");
    assert_eq!(declared(&messages)[0]["name"], "docs-server");
    fs::remove_dir_all(path).expect("cleanup");
}

#[tokio::test]
async fn the_agent_start_route_declares_the_tool_servers() {
    let path = workspace_with_tools();
    let state = AppState::try_new_in(path.clone()).expect("state");
    let app = crate::app(state.clone());
    let (status, body) = write_on(
        &app,
        Method::POST,
        "/api/agents/opencode/start",
        agent_body(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let session = settled_session(&state, body["conversationId"].as_str().expect("id")).await;
    assert_eq!(
        declared(&session.turns[0].messages)[0]["name"],
        "docs-server"
    );
    fs::remove_dir_all(path).expect("cleanup");
}

#[tokio::test]
async fn both_agent_routes_refuse_a_missing_program() {
    let path = start_work_workspace();
    install_tools(&path, MISSING);
    echo_servers(&path);
    let state = AppState::try_new_in(path.clone()).expect("state");
    let app = crate::app(state.clone());
    for route in ["run", "start"] {
        let uri = format!("/api/agents/opencode/{route}");
        let (status, body) = write_on(&app, Method::POST, &uri, agent_body()).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{route}: {body}");
        assert!(
            body["error"].as_str().is_some_and(|m| m.contains("docs")),
            "{body}"
        );
    }
    fs::remove_dir_all(path).expect("cleanup");
}

#[tokio::test]
async fn tool_servers_without_an_active_project_is_the_empty_default() {
    let root = std::env::temp_dir().join(format!("fluid-tool-servers-none-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("workspace");
    let state = AppState::try_new_in(root.clone()).expect("state");
    let (status, body) = get_on(&crate::app(state), "/api/tool-servers").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({ "servers": [] }));
    fs::remove_dir_all(root).expect("cleanup");
}

#[tokio::test]
async fn tool_servers_lists_the_joined_command_and_the_refusal_for_a_missing_program() {
    let path = start_work_workspace();
    install_tools(&path, MISSING);
    let state = AppState::try_new_in(path.clone()).expect("state");
    let (status, body) = get_on(&crate::app(state), "/api/tool-servers").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body["servers"],
        json!([{ "pluginId": "docs", "name": "docs-server", "command": format!("{MISSING} --stdio") }])
    );
    let refusal = body["refusal"].as_str().expect("refusal");
    assert!(
        refusal.contains("not on PATH") && refusal.contains(MISSING),
        "{refusal}"
    );
    fs::remove_dir_all(path).expect("cleanup");
}

#[tokio::test]
async fn tool_servers_has_no_refusal_when_every_program_is_found() {
    let path = start_work_workspace();
    install_tools(&path, &python3());
    let state = AppState::try_new_in(path.clone()).expect("state");
    let (_, body) = get_on(&crate::app(state), "/api/tool-servers").await;
    assert!(body.get("refusal").is_none(), "{body}");
    assert_eq!(
        body["servers"][0]["command"],
        format!("{} --stdio", python3())
    );
    fs::remove_dir_all(path).expect("cleanup");
}

#[tokio::test]
async fn tool_servers_lists_pharo_with_the_default_plexus_command_for_a_pharo_project() {
    // An empty command cannot reach here: the project is validated on load (see `view_for` tests).
    let path = start_work_workspace();
    let manifest = path.join(".fluid-coding/project.json");
    fs::write(
        &manifest,
        json!({
            "version": 1, "id": "p", "name": "P", "kind": "pharo",
            "repos": [{ "key": "model", "remoteUrl": "https://github.com/badetitou/Model.git" }],
        })
        .to_string(),
    )
    .expect("manifest");
    let state = AppState::try_new_in(path.clone()).expect("state");
    let (status, body) = get_on(&crate::app(state), "/api/tool-servers").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body["servers"],
        json!([{ "pluginId": "pharo", "name": "pharo",
                 "command": "npx --yes @evref-bl/plexus mcp --project ." }])
    );
    fs::remove_dir_all(path).expect("cleanup");
}
