//! HTTP surface for agent plugins. Mount with `.nest("/agents", agents::api(state))` so the
//! advertised paths are `GET /api/agents/plugins` and `POST /api/agents/{id}/run`.

use axum::{
    Json, Router,
    extract::{Path, State},
    routing::get,
    routing::post,
};
use fluid_core::{
    AgentRequest, AgentResponse, AttachmentRef, MAX_ATTACHMENTS, PluginKind, PluginManifest,
    QuestionAnswer, TaskDraft, TaskDraftSource, TrustMode, is_absolute_attachment_path,
};
use fluid_index::{check_attachments, describe_attachment};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::{AppState, agents, error::ApiError};

pub(crate) fn api() -> Router<AppState> {
    Router::new()
        .route("/plugins", get(plugins))
        .route("/attachments", post(attach))
        .route("/{id}/run", post(run))
        .route("/{id}/start", post(start))
        .route("/runs/{conversation_id}/stop", post(stop))
        .route("/runs/{conversation_id}/answer", post(answer))
}

/// `stopped` is false when no run is in flight for the conversation, for example one that already finished.
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StopRunResponse {
    pub(crate) stopped: bool,
}

/// Kills the process of the run in flight for a conversation. The run settles as failed: a streamed
/// run writes that failure into its pending turn, so the transcript never stays pending.
pub(crate) async fn stop(Path(conversation_id): Path<String>) -> Json<StopRunResponse> {
    Json(StopRunResponse {
        stopped: agents::stop_run(&conversation_id),
    })
}

/// `answered` is false when the run is no longer waiting for answers, so the question is closed.
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AnswerQuestionResponse {
    pub(crate) answered: bool,
}

/// Hands the user's answer to the run waiting on it. The run sends it on to the agent (ADR-0044).
pub(crate) async fn answer(
    Path(conversation_id): Path<String>,
    Json(answer): Json<QuestionAnswer>,
) -> Json<AnswerQuestionResponse> {
    Json(AnswerQuestionResponse {
        answered: agents::answer_question(&conversation_id, answer),
    })
}

/// The conversation a streamed run writes into; the client reads it while the run goes on.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StartAgentResponse {
    conversation_id: String,
    agent: String,
}

/// The agents the registry can run. An installed agent manifest that is not bound yet (R4b) is
/// listed by `GET /api/plugins`, not offered here, because a run on it would fail.
pub(crate) async fn plugins(
    State(state): State<AppState>,
) -> Result<Json<Vec<PluginManifest>>, ApiError> {
    let plugins = state.plugins().await;
    let registry = &plugins.registry;
    Ok(Json(
        registry
            .manifests(PluginKind::Agent)
            .filter(|manifest| registry.is_bound(&manifest.id))
            .cloned()
            .collect(),
    ))
}

/// Checks the attachment references of a message and records each file's status (ADR-0049). A
/// malformed reference is refused; a missing or unsupported file is not: its status goes to the agent
/// so the reply can say so.
pub(crate) fn prepare_attachments(request: &mut AgentRequest) -> Result<(), ApiError> {
    if request.attachments.len() > MAX_ATTACHMENTS {
        return Err(ApiError::bad_request("too many attachments in one message"));
    }
    if request
        .attachments
        .iter()
        .any(|attachment| !is_absolute_attachment_path(&attachment.absolute_path))
    {
        return Err(ApiError::bad_request("attachment paths must be absolute"));
    }
    check_attachments(&mut request.attachments);
    for attachment in &request.attachments {
        tracing::info!(
            attachment = %attachment.name,
            media_type = %attachment.media_type,
            status = ?attachment.status,
            "attachment read decided for a chat run"
        );
    }
    Ok(())
}

/// The path a user picked for a chat message, as sent by the UI (ADR-0049).
#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AttachPathRequest {
    pub(crate) path: String,
}

/// Builds the reference for a picked file and reports its status at attach time, so the chip can
/// show "not supported" or "missing" before the message is sent. Nothing is copied.
pub(crate) async fn attach(
    Json(body): Json<AttachPathRequest>,
) -> Result<Json<AttachmentRef>, ApiError> {
    describe_picked(&body.path).map(Json)
}

fn describe_picked(path: &str) -> Result<AttachmentRef, ApiError> {
    let path = path.trim();
    if path.is_empty() {
        return Err(ApiError::bad_request("attachment path must not be empty"));
    }
    if !is_absolute_attachment_path(path) {
        return Err(ApiError::bad_request("attachment paths must be absolute"));
    }
    Ok(describe_attachment(path))
}

/// Where a chat run works (ADR-0040). In `ask` or `auto` the run works in the task's worktree: the
/// existing one, or a new one created on the first message of a task that is in the workspace, as Start
/// work does. An `auto` chat that is not about a task gets its own local task on the board, titled
/// from its first message, and every later message of that conversation works in the same task.
/// `task`, and an `ask` chat that is not about a task, stay read-only in the active project.
async fn chat_workdir(
    state: &AppState,
    request: &mut AgentRequest,
) -> Result<Option<agents::Workdir>, ApiError> {
    let Some(project) = state.inner.projects.read().await.active() else {
        return Ok(None);
    };
    if request.trust != TrustMode::Task {
        if let Some(workdir) = task_worktree(state, &project, &request.task_key).await? {
            return Ok(Some(workdir));
        }
        if request.trust == TrustMode::Auto {
            let key = match conversation_task(state, request).await {
                Some(key) => key,
                None => create_chat_task(state, request).await?,
            };
            request.task_key = key.clone();
            if let Some(workdir) = task_worktree(state, &project, &key).await? {
                return Ok(Some(workdir));
            }
        }
    }
    Ok(Some(agents::Workdir::Project(PathBuf::from(
        project.workspace_root,
    ))))
}

/// Puts the conversation's earlier turns in front of the message the agent receives: a run starts a
/// fresh agent session, so it would not see them. Returns the message the user typed, which is what the
/// chat shows as the turn's prompt.
async fn add_history(state: &AppState, request: &mut AgentRequest) -> String {
    let shown = request.prompt.clone();
    let Some(conversation) = request.conversation_id.clone() else {
        return shown;
    };
    let history = state
        .inner
        .chat_sessions
        .lock()
        .await
        .history(&conversation);
    if let Some(history) = history {
        request.prompt = format!("{history}\n\nCurrent message:\n{shown}");
    }
    shown
}

/// The local task an earlier message of this conversation was bound to, while it is still on the board.
async fn conversation_task(state: &AppState, request: &AgentRequest) -> Option<String> {
    let conversation = request.conversation_id.as_deref()?;
    let bound = state
        .inner
        .chat_sessions
        .lock()
        .await
        .get(conversation)
        .ok()?
        .task_key;
    let workspace = state.workspace().await;
    let known = workspace.tasks.read().await.get(&bound).is_some();
    known.then_some(bound)
}

/// Creates the local task that owns an `auto` chat's worktree and returns its key.
async fn create_chat_task(state: &AppState, request: &AgentRequest) -> Result<String, ApiError> {
    let workspace = state.workspace().await;
    let mut tasks = workspace.tasks.write().await;
    let draft = TaskDraft {
        title: chat_task_title(&request.prompt),
        body: request.prompt.clone(),
        source: TaskDraftSource::Local,
        parent: None,
        labels: Vec::new(),
        milestone: None,
    };
    let created = super::task_local::create_chat(state, &mut tasks, draft).await?;
    Ok(created.key)
}

/// The board title of a chat task: the first non-empty line of the message, shortened.
fn chat_task_title(prompt: &str) -> String {
    const MAX: usize = 80;
    let line = prompt
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("Chat task");
    if line.chars().count() <= MAX {
        return line.to_string();
    }
    let shortened: String = line.chars().take(MAX - 1).collect();
    format!("{shortened}…")
}

/// The task's worktree, created when missing. `None` when the key is not a task of the workspace.
async fn task_worktree(
    state: &AppState,
    project: &fluid_core::Project,
    key: &str,
) -> Result<Option<agents::Workdir>, ApiError> {
    let repository = state.repository().await?;
    if let Some(path) = repository.existing_task_worktree(project, key) {
        return Ok(Some(agents::Workdir::TaskWorktree(path)));
    }
    let workspace = state.workspace().await;
    let Some(task) = workspace.tasks.read().await.get(key).cloned() else {
        return Ok(None);
    };
    let branch = task
        .branch
        .clone()
        .unwrap_or_else(|| fluid_core::branch_name(&task));
    let worktree_project = project.clone();
    let worktree_key = task.key.clone();
    let worktree_branch = branch.clone();
    let worktree = tokio::task::spawn_blocking(move || {
        repository.start_task_worktree(&worktree_project, &worktree_key, &worktree_branch, None)
    })
    .await
    .map_err(|error| ApiError::internal(format!("worktree task stopped: {error}")))??;
    // Start work records the branch and moves the task to In Progress; a chat run on it does the same.
    super::task_local::mark_started(state, &task, &branch).await?;
    Ok(Some(agents::Workdir::TaskWorktree(worktree.path)))
}

/// Patches of a worktree run target that worktree; a project run targets the project.
fn patch_root(workdir: Option<&agents::Workdir>) -> Option<PathBuf> {
    match workdir {
        Some(agents::Workdir::TaskWorktree(path)) => Some(path.clone()),
        Some(agents::Workdir::Project(_)) | None => None,
    }
}

pub(crate) async fn run(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(mut request): Json<AgentRequest>,
) -> Result<Json<AgentResponse>, ApiError> {
    if request.task_key.trim().is_empty() {
        return Err(ApiError::bad_request("taskKey must not be empty"));
    }
    prepare_attachments(&mut request)?;
    let workdir = chat_workdir(&state, &mut request).await?;
    let shown = add_history(&state, &mut request).await;
    let mut recorded = request.clone();
    recorded.prompt = shown;
    let root = patch_root(workdir.as_ref());
    let tools = agents::tool_servers::for_active_project(&state).await?;
    let context = agents::RunContext {
        must_be_gated: false,
        cwd: workdir,
        tools,
        telemetry_key: request
            .conversation_id
            .as_deref()
            .unwrap_or(&request.task_key),
        model: request.model.as_deref(),
    };
    let agent = agents::for_run(&state, Some(&id), context).await?;
    let mut response = agent.run(&request).await.map_err(ApiError::bad_request)?;
    let provider = response.agent.clone();
    agents::record_run(&state, &provider, &recorded, &mut response, root).await?;
    Ok(Json(response))
}

/// Starts a run and returns at once: the pending turn is written first, then the agent reports
/// progress into it (text and tool calls) until it settles with its answer or its failure.
pub(crate) async fn start(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(mut request): Json<AgentRequest>,
) -> Result<Json<StartAgentResponse>, ApiError> {
    if request.task_key.trim().is_empty() {
        return Err(ApiError::bad_request("taskKey must not be empty"));
    }
    prepare_attachments(&mut request)?;
    let workdir = chat_workdir(&state, &mut request).await?;
    let root = patch_root(workdir.as_ref());
    let tools = agents::tool_servers::for_active_project(&state).await?;
    let conversation_id = request
        .conversation_id
        .clone()
        .unwrap_or_else(agents::new_conversation_id);
    request.conversation_id = Some(conversation_id.clone());
    let context = agents::RunContext {
        must_be_gated: false,
        cwd: workdir,
        tools,
        telemetry_key: &conversation_id,
        model: request.model.as_deref(),
    };
    let agent = agents::for_run(&state, Some(&id), context).await?;
    let shown = add_history(&state, &mut request).await;
    // The conversation exists before the run, so the client can open it and follow the progress.
    state
        .inner
        .chat_sessions
        .lock()
        .await
        .start_run_with_title(
            &conversation_id,
            &id,
            &request,
            &shown,
            &crate::time::now_iso(),
            None,
        )?;
    tokio::spawn(agents::settle_background_run(
        state.clone(),
        agent,
        request,
        root,
    ));
    Ok(Json(StartAgentResponse {
        conversation_id,
        agent: id,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::{Body, to_bytes};
    use axum::http::{Request, StatusCode, header};
    use serde_json::{Value, json};
    use tower::ServiceExt;

    fn local_api() -> Router {
        Router::new()
            .route("/plugins", get(plugins))
            .route("/{id}/run", post(run))
            .with_state(crate::routes::test_support::state())
    }

    async fn post_json(uri: &str, body: Value) -> (StatusCode, Value) {
        let response = local_api()
            .oneshot(
                Request::post(uri)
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
        // A rejected body (e.g. an unknown trust) is plain text: keep the status, drop the body.
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    #[tokio::test]
    async fn lists_plugin_manifests() {
        let response = local_api()
            .oneshot(
                Request::get("/plugins")
                    .body(Body::empty())
                    .expect("request"),
            )
            .await
            .expect("response");
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = to_bytes(response.into_body(), 1_000_000)
            .await
            .expect("body");
        let plugins: Vec<Value> = serde_json::from_slice(&bytes).expect("json");
        let ids: Vec<&str> = plugins
            .iter()
            .filter_map(|plugin| plugin["id"].as_str())
            .collect();
        assert_eq!(ids, ["fake", "opencode", "claude-code", "codex"]);
    }

    #[tokio::test]
    async fn runs_the_fake_agent_and_returns_a_patch_proposal() {
        let (status, body) = post_json(
            "/fake/run",
            // Not a workspace task: `ask` stays in the project instead of creating a worktree.
            json!({ "taskKey": "chat:fake", "prompt": "fix the parser", "trust": "ask" }),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["agent"], "fake");
        assert_eq!(body["patches"].as_array().expect("patches").len(), 1);
    }

    #[tokio::test]
    async fn a_task_run_returns_no_patch_and_legacy_trust_is_refused() {
        let (status, body) = post_json(
            "/fake/run",
            json!({ "taskKey": "local:12", "prompt": "fix the parser", "trust": "task" }),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert!(body["patches"].as_array().expect("patches").is_empty());
        for legacy in ["propose", "edit"] {
            let (status, _) = post_json(
                "/fake/run",
                json!({ "taskKey": "local:12", "prompt": "fix", "trust": legacy }),
            )
            .await;
            assert!(status.is_client_error(), "{legacy} gave {status}");
        }
    }

    #[tokio::test]
    async fn start_returns_a_conversation_that_settles_in_the_background() {
        let state = crate::routes::test_support::state();
        let app = Router::new()
            .route("/{id}/start", post(start))
            .with_state(state.clone());
        let response = app
            .oneshot(
                Request::post("/fake/start")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({ "taskKey": "chat:fake", "prompt": "fix the parser", "trust": "ask" })
                            .to_string(),
                    ))
                    .expect("request"),
            )
            .await
            .expect("response");
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = to_bytes(response.into_body(), 1_000_000)
            .await
            .expect("body");
        let body: Value = serde_json::from_slice(&bytes).expect("json");
        assert_eq!(body["agent"], "fake");
        let conversation = body["conversationId"].as_str().expect("conversation id");
        // The fake agent answers at once; the turn is either still pending or already settled.
        for _ in 0..100 {
            let session = state
                .inner
                .chat_sessions
                .lock()
                .await
                .get(conversation)
                .expect("session");
            if !session.turns[0].pending {
                assert_eq!(session.turns[0].patches.len(), 1);
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        panic!("the background run never settled");
    }

    #[tokio::test]
    async fn stopping_a_conversation_without_a_run_reports_nothing_stopped() {
        let app = Router::new().route("/runs/{conversation_id}/stop", post(stop));
        let response = app
            .oneshot(
                Request::post("/runs/chat-not-running/stop")
                    .body(Body::empty())
                    .expect("request"),
            )
            .await
            .expect("response");
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = to_bytes(response.into_body(), 1_000_000)
            .await
            .expect("body");
        let body: Value = serde_json::from_slice(&bytes).expect("json");
        assert_eq!(body, json!({ "stopped": false }));
    }

    #[tokio::test]
    async fn the_fluid_agent_is_gone_from_the_registry() {
        let (status, body) = post_json(
            "/fluid/run",
            json!({ "taskKey": "local:12", "prompt": "fix the parser" }),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(body["code"], "unknownAgent");
    }

    #[tokio::test]
    async fn unknown_plugin_is_not_found_and_blank_task_key_is_rejected() {
        let (status, _) = post_json(
            "/does-not-exist/run",
            json!({ "taskKey": "local:12", "prompt": "go" }),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);

        let (status, body) =
            post_json("/fake/run", json!({ "taskKey": " ", "prompt": "go" })).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(body["error"].as_str().is_some());
    }
}

#[cfg(test)]
mod attachment_tests {
    use super::*;
    use fluid_core::{AttachmentRef, AttachmentStatus, TrustMode};

    fn request_with(attachments: Vec<AttachmentRef>) -> AgentRequest {
        AgentRequest {
            model: None,
            attachments,
            conversation_id: None,
            task_key: "chat".into(),
            prompt: "Summarise the spec".into(),
            trust: TrustMode::Task,
            files: Vec::new(),
            brief: None,
        }
    }

    fn reference(path: &str) -> AttachmentRef {
        AttachmentRef {
            id: path.into(),
            name: "spec.pdf".into(),
            absolute_path: path.into(),
            media_type: "application/pdf".into(),
            size_bytes: None,
            modified_at: None,
            status: None,
        }
    }

    #[test]
    fn a_relative_attachment_path_is_refused() {
        let mut request = request_with(vec![reference("docs/spec.pdf")]);
        assert!(prepare_attachments(&mut request).is_err());
    }

    #[test]
    fn too_many_attachments_are_refused() {
        let refs = (0..=MAX_ATTACHMENTS)
            .map(|i| reference(&format!("/tmp/fluid-missing-{i}.pdf")))
            .collect();
        assert!(prepare_attachments(&mut request_with(refs)).is_err());
    }

    #[test]
    fn a_missing_file_is_accepted_and_marked_missing() {
        let mut request = request_with(vec![reference("/tmp/fluid-missing-never-there.pdf")]);
        prepare_attachments(&mut request).expect("missing files reach the agent");
        assert_eq!(
            request.attachments[0].status,
            Some(AttachmentStatus::Missing)
        );
    }

    #[test]
    fn attach_refuses_a_relative_or_empty_path() {
        assert!(describe_picked("docs/spec.pdf").is_err());
        assert!(describe_picked("   ").is_err());
    }

    #[test]
    fn attach_reports_the_status_of_a_picked_file() {
        let attachment = describe_picked("/tmp/fluid-attach-never-created.pdf")
            .expect("an absolute path is accepted");
        assert_eq!(attachment.name, "fluid-attach-never-created.pdf");
        assert_eq!(attachment.media_type, "application/pdf");
        assert_eq!(attachment.status, Some(AttachmentStatus::Missing));
    }
}

#[cfg(test)]
#[path = "agents_workdir_tests.rs"]
mod workdir_tests;

#[cfg(test)]
mod chat_task_title_tests {
    use super::chat_task_title;

    #[test]
    fn the_title_is_the_first_non_empty_line_shortened() {
        assert_eq!(
            chat_task_title("\n  Fix the login  \nmore detail"),
            "Fix the login"
        );
        assert_eq!(chat_task_title("   \n"), "Chat task");
        let long = "x".repeat(200);
        let title = chat_task_title(&long);
        assert_eq!(title.chars().count(), 80);
        assert!(title.ends_with('…'));
    }
}
