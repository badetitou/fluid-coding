use std::fs;

use axum::{Router, http::StatusCode};
use fluid_core::session_graph::SessionGraph;

use super::session_analysis_tests::{get_json, seed_chat, workspace};
use crate::AppState;

fn issue(root: &std::path::Path, file: &str, text: &str) {
    let dir = root.join(".claude/issues");
    fs::create_dir_all(&dir).expect("issues dir");
    fs::write(dir.join(file), text).expect("issue");
}

fn app_with_tickets(label: &str) -> (Router, std::path::PathBuf) {
    let root = workspace(label);
    fs::create_dir_all(&root).expect("workspace");
    fs::create_dir_all(root.join(".fluid-coding")).expect("config");
    fs::write(
        root.join(".fluid-coding/project.json"),
        r#"{"version":1,"id":"p","name":"P","repos":[{"key":"app","path":"."}]}"#,
    )
    .expect("manifest");
    issue(
        &root,
        "1-epic.md",
        "---\nid: 1\ntitle: The epic\nstatus: todo\n---\n## Context\nP.\n",
    );
    for id in [2, 3] {
        issue(
            &root,
            &format!("{id}-step.md"),
            &format!(
                "---\nid: {id}\ntitle: Step {id}\nstatus: todo\nparent: 1\n---\n## Context\nS.\n"
            ),
        );
    }
    issue(
        &root,
        "4-solo.md",
        "---\nid: 4\ntitle: Solo\nstatus: todo\n---\n## Context\nS.\n",
    );
    seed_chat(&root, "chat-a", "local:2", "agent-a");
    seed_chat(&root, "chat-b", "local:3", "agent-b");
    seed_chat(&root, "chat-solo", "local:4", "agent-solo");
    let state = AppState::try_new_in(root.clone()).expect("state");
    (Router::new().nest("/api", crate::routes::api(state)), root)
}

#[tokio::test]
async fn a_parent_groups_the_sessions_of_its_children() {
    let (app, root) = app_with_tickets("parent-group");
    let (status, body) = get_json(&app, "/api/session-analysis?parent=local%3A1").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let graph: SessionGraph = serde_json::from_value(body).expect("graph");
    let mut ids: Vec<&str> = graph.sessions.iter().map(|s| s.id.as_str()).collect();
    ids.sort_unstable();
    assert_eq!(ids, ["chat-a", "chat-b"]);
    let group = graph
        .nodes
        .iter()
        .find(|n| n.kind == "task")
        .expect("group node");
    assert_eq!(group.label, "The epic");
    let mut targets: Vec<&str> = graph
        .edges
        .iter()
        .filter(|e| e.source == group.id)
        .map(|e| e.target.as_str())
        .collect();
    targets.sort_unstable();
    assert_eq!(targets, ["session:chat-a", "session:chat-b"]);
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn an_unknown_parent_is_a_404_and_ids_stay_unchanged() {
    let (app, root) = app_with_tickets("parent-unknown");
    let (status, _) = get_json(&app, "/api/session-analysis?parent=local%3A99").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, body) = get_json(&app, "/api/session-analysis?ids=chat-solo").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let graph: SessionGraph = serde_json::from_value(body).expect("graph");
    assert_eq!(graph.sessions.len(), 1);
    assert!(graph.nodes.iter().all(|n| n.kind != "task"));
    let _ = fs::remove_dir_all(root);
}
