use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use fluid_core::{
    ChatSession, ChatTurn, SessionStatus, TrustMode,
    session_graph::{SessionGraph, TraceSpan},
};
use serde_json::Value;
use tower::ServiceExt;

use crate::AppState;

pub(super) fn workspace(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    std::env::temp_dir().join(format!(
        "fluid-analysis-{label}-{nanos}-{}",
        std::process::id()
    ))
}

pub(super) fn state(label: &str) -> (AppState, PathBuf) {
    let root = workspace(label);
    fs::create_dir_all(&root).expect("workspace");
    (AppState::try_new_in(root.clone()).expect("state"), root)
}

fn span(span_id: &str, conversation: &str, session: &str, start_ms: i64) -> TraceSpan {
    TraceSpan {
        span_id: span_id.into(),
        parent_span_id: None,
        trace_id: "trace-1".into(),
        conversation_id: Some(conversation.into()),
        session_id: Some(session.into()),
        operation: "chat".into(),
        name: "chat".into(),
        agent_name: Some("fake".into()),
        provider_name: Some("fake".into()),
        start_ms,
        end_ms: start_ms + 10,
        duration_ms: 10,
        tokens: None,
        error_type: None,
        tool_name: None,
        tool_call_id: None,
        content_ref: None,
        attributes: Vec::new(),
        ..Default::default()
    }
}

pub(super) fn seed_chat(root: &Path, id: &str, task_key: &str, agent_session: &str) {
    let path = root.join(format!(".fluid-coding/sessions/{id}.json"));
    fs::create_dir_all(path.parent().expect("sessions dir")).expect("create sessions");
    let chat = ChatSession {
        id: id.into(),
        title: "Parser work".into(),
        created_at: "2026-01-01T00:00:00Z".into(),
        updated_at: "2026-01-01T00:01:00Z".into(),
        task_key: task_key.into(),
        agent: "fake".into(),
        trust: TrustMode::Task,
        turns: vec![ChatTurn {
            prompt: "Fix the parser".into(),
            agent_session: agent_session.into(),
            messages: Vec::new(),
            patches: Vec::new(),
            narrative: None,
            created_at: "2026-01-01T00:00:00Z".into(),
            pending: false,
            tools: Vec::new(),
            attachments: Vec::new(),
            context: None,
            model: None,
            usage: None,
            started_at: None,
            ended_at: None,
            cost: None,
        }],
    };
    fs::write(path, serde_json::to_string(&chat).expect("serialize chat")).expect("write chat");
}

pub(super) async fn get_json(app: &Router, uri: &str) -> (StatusCode, Value) {
    let response = app
        .clone()
        .oneshot(Request::get(uri).body(Body::empty()).expect("request"))
        .await
        .expect("response");
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 4_000_000)
        .await
        .expect("body");
    let body = serde_json::from_slice(&bytes)
        .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()));
    (status, body)
}

#[tokio::test]
async fn batches_two_sessions_in_one_request() {
    let (state, root) = state("batch");
    seed_chat(&root, "chat-1", "local:1", "agent-9");
    state
        .inner
        .sessions
        .write()
        .await
        .push(fluid_core::AgentSession {
            id: "agent-9".into(),
            provider: "fake".into(),
            model: None,
            title: "External run".into(),
            status: SessionStatus::Idle,
            files: 0,
            additions: None,
            deletions: None,
            note: String::new(),
        });
    {
        let store = state.inner.traces.lock().await;
        store
            .append(
                "chat-1",
                &[
                    span("span-1", "chat-1", "agent-9", 10),
                    span("span-2", "chat-1", "agent-9", 20),
                ],
            )
            .expect("chat spans");
        store
            .append("agent-9", &[span("span-3", "agent-9", "agent-9", 30)])
            .expect("agent spans");
    }
    let router = Router::new().nest("/api", crate::routes::api(state));
    let (status, body) = get_json(
        &router,
        "/api/session-analysis?ids=chat-1,agent-9&expand=span-2",
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let graph: SessionGraph = serde_json::from_value(body).expect("graph");
    let ids = graph
        .sessions
        .iter()
        .map(|session| session.id.as_str())
        .collect::<Vec<_>>();
    assert_eq!(ids, ["agent-9", "chat-1"]);
    assert!(graph.stats.node_count >= 2, "both sessions are nodes");
    assert!(graph.stats.tool_call_count == 0);
    let _ = fs::remove_dir_all(root);
}

async fn state_with_task_worktree(label: &str) -> (AppState, PathBuf, PathBuf) {
    let root = workspace(label);
    fs::create_dir_all(root.join(".fluid-coding")).expect("config dir");
    fs::create_dir_all(root.join(".claude/issues")).expect("issues");
    fs::write(
        root.join(".fluid-coding/project.json"),
        r#"{"version":1,"id":"review-one","name":"Review one","repos":[{"key":"app","path":"."}]}"#,
    )
    .expect("manifest");
    fs::write(root.join("a.txt"), "one\n").expect("source");
    fs::write(
        root.join(".claude/issues/1-first.md"),
        "---\nid: 1\ntitle: First task\nstatus: todo\n---\nBody\n",
    )
    .expect("issue");
    let git = |args: &[&str]| {
        let status = std::process::Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(args)
            .status()
            .expect("git");
        assert!(status.success(), "git {args:?} failed");
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["add", "a.txt"]);
    git(&["commit", "-q", "-m", "init"]);

    let state = AppState::try_new_in(root.clone()).expect("state");
    let project = state
        .inner
        .projects
        .read()
        .await
        .active()
        .expect("active project");
    let worktree = state
        .repository()
        .await
        .expect("workspace plugin")
        .start_task_worktree(&project, "local:1", "1-first-task", None)
        .expect("worktree");
    *state.inner.review.write().await = Some(crate::review::ReviewTarget {
        branch: "1-first-task".into(),
        path: worktree.path.clone(),
        base: "main".into(),
    });
    (state, root, worktree.path)
}

#[tokio::test]
async fn reviewing_a_task_worktree_scopes_session_analysis_to_its_run() {
    let (state, root, worktree) = state_with_task_worktree("review-scope").await;
    assert!(worktree.is_dir(), "the task worktree exists");
    seed_chat(&root, "chat-task", "local:1", "agent-task");
    seed_chat(&root, "chat-other", "local:2", "agent-other");
    {
        let store = state.inner.traces.lock().await;
        store
            .append(
                "chat-task",
                &[span("task-span", "chat-task", "agent-task", 10)],
            )
            .expect("task spans");
        store
            .append(
                "chat-other",
                &[span("other-span", "chat-other", "agent-other", 20)],
            )
            .expect("other spans");
    }
    let router = Router::new().nest("/api", crate::routes::api(state.clone()));

    let (status, body) = get_json(&router, "/api/session-analysis?ids=chat-task,chat-other").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let graph: SessionGraph = serde_json::from_value(body).expect("scoped graph");
    assert_eq!(
        graph
            .sessions
            .iter()
            .map(|session| session.id.as_str())
            .collect::<Vec<_>>(),
        ["chat-task"]
    );
    let span_ids: Vec<&str> = graph
        .nodes
        .iter()
        .filter_map(|node| node.span_id.as_deref())
        .collect();
    assert_eq!(span_ids, ["task-span"]);

    // Switching back to the main checkout makes the other runs visible again.
    *state.inner.review.write().await = None;
    let (status, body) = get_json(&router, "/api/session-analysis?ids=chat-task,chat-other").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let graph: SessionGraph = serde_json::from_value(body).expect("main graph");
    assert_eq!(graph.sessions.len(), 2);
    let span_ids: Vec<&str> = graph
        .nodes
        .iter()
        .filter_map(|node| node.span_id.as_deref())
        .collect();
    assert_eq!(span_ids, ["task-span", "other-span"]);
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn unknown_ids_produce_empty_sessions_not_errors() {
    let (state, root) = state("unknown");
    let router = Router::new().nest("/api", crate::routes::api(state));
    let (status, body) = get_json(&router, "/api/session-analysis?ids=missing").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let graph: SessionGraph = serde_json::from_value(body).expect("graph");
    assert_eq!(graph.sessions.len(), 1);
    assert_eq!(graph.sessions[0].id, "missing");
    assert!(
        graph
            .nodes
            .iter()
            .all(|node| node.span_id.as_deref() != Some("missing"))
    );
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn rejects_bad_ids_and_out_of_range_options() {
    let (state, root) = state("invalid");
    let router = Router::new().nest("/api", crate::routes::api(state));
    for uri in [
        "/api/session-analysis",
        "/api/session-analysis?ids=../secret",
        "/api/session-analysis?ids=chat-1&maxNodes=0",
        "/api/session-analysis?ids=chat-1&maxCallsPerBatch=1000",
        "/api/session-analysis?ids=chat-1,chat-2,chat-3,chat-4,chat-5,chat-6,chat-7,chat-8,chat-9,chat-10,chat-11,chat-12,chat-13,chat-14,chat-15,chat-16,chat-17,chat-18,chat-19,chat-20,chat-21",
    ] {
        let (status, body) = get_json(&router, uri).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{uri}: {body}");
    }
    let _ = fs::remove_dir_all(root);
}
