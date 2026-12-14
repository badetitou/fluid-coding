//! The task routes that moved onto the Forge port reach the plugin the registry holds: board and
//! queue refresh, close, merge, checks, linked requests and opening a request. A recording fake
//! plugin proves each call; an operation it refuses is a 422; error bodies never carry credentials.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};

use axum::{
    Router,
    http::{Method, StatusCode},
};
use fluid_core::{
    ChecksState, CreatedReview, ForgeCredentials, ForgeError, ForgeFuture, ForgeKind,
    ForgeOperation, ForgePort, ForgeReviewState, ForgeReviewSummary, LinkedPullRequest, NewReview,
    PluginError, PluginManifest, Task, forge_manifest,
};
use serde_json::{Value, json};

use super::test_support::{get_on, write_on};
use crate::{
    AppState,
    forge::tests::{MockServer, github_input},
    plugin_registry,
};

pub(super) const TOKEN: &str = "fake-task-token-5678";
const KEY: &str = "github%3Abadetitou%2Ffluid%237";

/// What a fake forge offers and answers; `calls` records what reached it.
#[derive(Clone)]
struct Fake {
    calls: Arc<Mutex<Vec<String>>>,
    tokens: Arc<Mutex<Vec<String>>>,
    offers_merge: bool,
    offers_linked: bool,
    /// The requests `linked_pull_requests` answers with; `None` makes the read fail.
    linked: Option<Vec<LinkedPullRequest>>,
    review_id: String,
}

impl Fake {
    fn new() -> Self {
        Self {
            calls: Arc::default(),
            tokens: Arc::default(),
            offers_merge: true,
            offers_linked: true,
            linked: Some(Vec::new()),
            review_id: "github:badetitou/fluid#8".into(),
        }
    }

    fn note(&self, call: String, credentials: &ForgeCredentials) {
        if let Ok(mut calls) = self.calls.lock() {
            calls.push(call);
        }
        if let Ok(mut tokens) = self.tokens.lock() {
            tokens.push(credentials.token.clone());
        }
    }

    fn calls(&self) -> Vec<String> {
        self.calls.lock().expect("calls").clone()
    }

    fn refuse<T: Send + 'static>(&self, operation: ForgeOperation) -> ForgeFuture<'static, T> {
        Box::pin(async move { Err(ForgeError::unsupported("forge:github", operation)) })
    }
}

fn issue() -> Value {
    json!({ "number": 7, "title": "Fix it", "state": "open",
        "created_at": "2026-12-01T00:00:00Z", "updated_at": "2026-12-01T00:00:00Z" })
}

impl ForgePort for Fake {
    fn manifest(&self) -> PluginManifest {
        forge_manifest(ForgeKind::GitHub)
    }

    fn kind(&self) -> ForgeKind {
        ForgeKind::GitHub
    }

    fn repository_slug(&self, remote: &str) -> Option<String> {
        fluid_core::github_slug(remote)
    }

    fn issue_task(&self, slug: &str, issue: &Value) -> Option<Task> {
        fluid_core::github_issue_task(slug, issue)
    }

    fn list_issues<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        slug: &'a str,
    ) -> ForgeFuture<'a, Vec<Value>> {
        self.note(format!("list_issues {slug}"), credentials);
        Box::pin(async { Ok(vec![issue()]) })
    }

    fn open_reviews<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        slug: &'a str,
    ) -> ForgeFuture<'a, Vec<ForgeReviewSummary>> {
        self.note(format!("open_reviews {slug}"), credentials);
        let branch = fluid_core::github_issue_task(slug, &issue())
            .map(|task| fluid_core::branch_name(&task))
            .unwrap_or_default();
        let id = self.review_id.clone();
        Box::pin(async move {
            Ok(vec![ForgeReviewSummary {
                id,
                account_id: "acct-gh-1".into(),
                kind: ForgeKind::GitHub,
                title: "Fix it".into(),
                author: "fake".into(),
                state: ForgeReviewState::Open,
                source_branch: branch,
                target_branch: "main".into(),
                draft: false,
                url: "https://example.test/pull/8".into(),
                updated_at: "2026-12-01T00:00:00Z".into(),
            }])
        })
    }

    fn create_review<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        slug: &'a str,
        review: &'a NewReview,
    ) -> ForgeFuture<'a, CreatedReview> {
        self.note(
            format!("create_review {slug} {} -> {}", review.head, review.base),
            credentials,
        );
        Box::pin(async {
            Ok(CreatedReview {
                number: 9,
                url: "https://example.test/pull/9".into(),
            })
        })
    }

    fn merge_review<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        slug: &'a str,
        number: u64,
    ) -> ForgeFuture<'a, ()> {
        if !self.offers_merge {
            return self.refuse(ForgeOperation::MergeReview);
        }
        self.note(format!("merge_review {slug} {number}"), credentials);
        Box::pin(async { Ok(()) })
    }

    fn close_issue<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        slug: &'a str,
        number: u64,
    ) -> ForgeFuture<'a, ()> {
        self.note(format!("close_issue {slug} {number}"), credentials);
        Box::pin(async { Ok(()) })
    }

    fn linked_pull_requests<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        slug: &'a str,
        task: &'a Task,
    ) -> ForgeFuture<'a, Vec<LinkedPullRequest>> {
        if !self.offers_linked {
            return self.refuse(ForgeOperation::LinkedReviews);
        }
        self.note(format!("linked {slug} {}", task.key), credentials);
        let linked = self.linked.clone();
        Box::pin(async move {
            linked.ok_or_else(|| ForgeError::from(PluginError::new("forge", "GitHub is down")))
        })
    }

    fn linked_check_states<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        slug: &'a str,
        tasks: &'a [Task],
    ) -> ForgeFuture<'a, BTreeMap<String, ChecksState>> {
        if !self.offers_linked {
            return self.refuse(ForgeOperation::LinkedReviews);
        }
        self.note(format!("checks {slug} {}", tasks.len()), credentials);
        Box::pin(async { Ok(BTreeMap::new()) })
    }
}

pub(super) fn temp(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let unique = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "fluid-plugin-{tag}-{nanos}-{}-{unique}",
        std::process::id()
    ));
    fs::create_dir_all(&path).expect("temp dir");
    path
}

fn git(dir: &Path, args: &[&str]) {
    let output = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git runs");
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// A repo whose `origin` reads as `github.com/badetitou/fluid` but pushes to a local bare repo, with
/// one extra branch, so a task branch can be pushed without any network.
pub(super) fn workspace(branch: &str) -> PathBuf {
    let root = temp("task");
    let bare = temp("origin");
    git(&bare, &["init", "--bare", "-q"]);
    git(&root, &["init", "-q", "-b", "main"]);
    git(&root, &["config", "user.email", "test@example.test"]);
    git(&root, &["config", "user.name", "Test"]);
    git(&root, &["commit", "-q", "--allow-empty", "-m", "init"]);
    git(&root, &["branch", branch]);
    git(
        &root,
        &[
            "remote",
            "add",
            "origin",
            "https://github.com/badetitou/fluid.git",
        ],
    );
    let push_url = format!("url.{}.pushInsteadOf", bare.display());
    git(
        &root,
        &[
            "config",
            &push_url,
            "https://github.com/badetitou/fluid.git",
        ],
    );
    fs::create_dir_all(root.join(".fluid-coding")).expect("config dir");
    fs::write(
        root.join(".fluid-coding/project.json"),
        json!({ "version": 1, "id": "plugin-task", "name": "Plugin task",
            "repos": [{ "key": "app", "path": "." }], "settings": {} })
        .to_string(),
    )
    .expect("manifest");
    root
}

pub(super) async fn connect(state: &AppState, mock: Option<&MockServer>) {
    let input = match mock {
        Some(mock) => github_input(mock, TOKEN),
        None => serde_json::from_value(json!({
            "kind": "github", "label": "Fake", "username": "alice", "token": TOKEN,
        }))
        .expect("input"),
    };
    state
        .forge()
        .fetch(&fluid_core::ForgeRequest::AddAccount(input))
        .await
        .expect("account");
}

/// An app whose registry holds `fake` as the only Forge plugin.
async fn app_with(fake: Fake, branch: &str) -> (Router, AppState) {
    let state = AppState::try_new_in(workspace(branch)).expect("state");
    connect(&state, None).await;
    let analyses = crate::analysis_plugins::builtin_analyses(
        &state.inner.model,
        &state.inner.structure,
        &state.inner.ai_review,
    );
    let snapshot = plugin_registry::snapshot(
        vec![Arc::new(fake)],
        analyses,
        plugin_registry::builtin_workspaces(),
        None,
    );
    *state.inner.plugins.write().await = Arc::new(snapshot);
    (crate::app(state.clone()), state)
}

async fn on_board(app: &Router) {
    let (status, tasks) = get_on(app, "/api/tasks?source=github").await;
    assert_eq!(status, StatusCode::OK, "{tasks}");
    assert_eq!(tasks[0]["key"], "github:badetitou/fluid#7");
}

#[tokio::test]
async fn board_and_queue_refresh_read_issues_through_the_plugin() {
    let fake = Fake::new();
    let (app, state) = app_with(fake.clone(), "unused").await;
    on_board(&app).await;
    assert_eq!(
        fake.calls(),
        vec![
            "list_issues badetitou/fluid",
            "open_reviews badetitou/fluid"
        ]
    );

    let prefix = super::refresh_for_queue(&state).await.expect("queue");
    assert_eq!(prefix.as_deref(), Some("github:badetitou/fluid#"));
    assert_eq!(
        fake.calls().len(),
        4,
        "the queue refresh went through it too"
    );
    assert!(
        fake.tokens
            .lock()
            .expect("tokens")
            .iter()
            .all(|t| t == TOKEN)
    );
}

#[tokio::test]
async fn closing_a_forge_task_reaches_the_plugin() {
    let fake = Fake::new();
    let (app, _) = app_with(fake.clone(), "unused").await;
    on_board(&app).await;
    let (status, body) = write_on(
        &app,
        Method::POST,
        &format!("/api/tasks/{KEY}/archive"),
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(
        fake.calls()
            .contains(&"close_issue badetitou/fluid 7".to_string())
    );
}

#[tokio::test]
async fn merging_reaches_the_plugin_and_a_refusing_plugin_answers_422() {
    let fake = Fake::new();
    let (app, state) = app_with(fake.clone(), "unused").await;
    on_board(&app).await;
    let (status, body) = write_on(
        &app,
        Method::POST,
        &format!("/api/tasks/{KEY}/drop"),
        json!({ "column": "done" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["action"], "merge");
    assert_eq!(body["task"]["status"], "done");
    assert!(
        fake.calls()
            .contains(&"merge_review badetitou/fluid 8".to_string())
    );
    let workspace = state.workspace().await;
    let moved = workspace
        .tasks
        .read()
        .await
        .get("github:badetitou/fluid#7")
        .map(|task| task.status);
    assert_eq!(moved, Some(fluid_core::TaskStatus::Done), "the card moved");
    // Any other edit of a connected forge issue stays read-only.
    let (status, body) = write_on(
        &app,
        Method::PATCH,
        &format!("/api/tasks/{KEY}"),
        json!({ "title": "Renamed" }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert!(body.to_string().contains("read-only"), "{body}");

    let refusing = Fake {
        offers_merge: false,
        ..Fake::new()
    };
    let (app, state) = app_with(refusing, "unused").await;
    on_board(&app).await;
    let (status, body) = write_on(
        &app,
        Method::POST,
        &format!("/api/tasks/{KEY}/drop"),
        json!({ "column": "done" }),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(
        body.to_string().contains("does not support merging"),
        "{body}"
    );
    // A failed merge moves nothing.
    let workspace = state.workspace().await;
    let status = workspace
        .tasks
        .read()
        .await
        .get("github:badetitou/fluid#7")
        .map(|task| task.status);
    assert_eq!(status, Some(fluid_core::TaskStatus::InReview));
}

#[tokio::test]
async fn a_review_id_of_another_forge_is_refused_before_merging() {
    let fake = Fake {
        review_id: "gitlab:badetitou/fluid!8".into(),
        ..Fake::new()
    };
    let (app, _) = app_with(fake.clone(), "unused").await;
    on_board(&app).await;
    let (status, body) = write_on(
        &app,
        Method::POST,
        &format!("/api/tasks/{KEY}/drop"),
        json!({ "column": "done" }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert!(
        body.to_string().contains("does not belong to this forge"),
        "{body}"
    );
    assert!(
        fake.calls()
            .iter()
            .all(|call| !call.starts_with("merge_review"))
    );
}

#[tokio::test]
async fn checks_and_linked_requests_reach_the_plugin_or_answer_422() {
    let fake = Fake::new();
    let (app, _) = app_with(fake.clone(), "unused").await;
    on_board(&app).await;
    let (status, body) = get_on(&app, &format!("/api/tasks/checks?keys={KEY}")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, body) = get_on(&app, &format!("/api/tasks/{KEY}/pull-requests")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let calls = fake.calls();
    assert!(
        calls.contains(&"checks badetitou/fluid 1".to_string()),
        "{calls:?}"
    );
    assert!(calls.contains(&"linked badetitou/fluid github:badetitou/fluid#7".to_string()));

    let refusing = Fake {
        offers_linked: false,
        ..Fake::new()
    };
    let (app, _) = app_with(refusing, "unused").await;
    on_board(&app).await;
    let (status, _) = get_on(&app, &format!("/api/tasks/checks?keys={KEY}")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, _) = get_on(&app, &format!("/api/tasks/{KEY}/pull-requests")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

/// A local task moved to review on `branch`, ready to open a request.
async fn task_in_review(app: &Router, branch: &str) -> String {
    let (status, task) = write_on(
        app,
        Method::POST,
        "/api/tasks",
        json!({ "title": "Open me", "source": "local" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{task}");
    let key = task["key"].as_str().expect("key").replace(':', "%3A");
    let (status, body) = write_on(
        app,
        Method::PATCH,
        &format!("/api/tasks/{key}"),
        json!({ "status": "in_review", "branch": branch }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    key
}

#[tokio::test]
async fn opening_a_request_reaches_the_plugin() {
    let fake = Fake::new();
    let (app, _) = app_with(fake.clone(), "work").await;
    let key = task_in_review(&app, "work").await;
    let (status, body) = write_on(
        &app,
        Method::POST,
        &format!("/api/tasks/{key}/pull-request"),
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["number"], 9);
    assert!(
        fake.calls()
            .contains(&"create_review badetitou/fluid work -> main".to_string())
    );
}

#[tokio::test]
async fn a_refused_request_returns_the_reason_without_the_token() {
    let mock = MockServer::github();
    let state = AppState::try_new_in(workspace("denied")).expect("state");
    connect(&state, Some(&mock)).await;
    let app = crate::app(state);
    let key = task_in_review(&app, "denied").await;
    let (status, body) = write_on(
        &app,
        Method::POST,
        &format!("/api/tasks/{key}/pull-request"),
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_GATEWAY, "{body}");
    assert!(body.to_string().contains("Bad credentials"), "{body}");
    assert!(!body.to_string().contains(TOKEN), "{body}");
}

#[tokio::test]
async fn a_failed_forge_call_returns_no_credentials() {
    // An unreachable instance: the call fails at the connection, and neither the account's token
    // nor its address may appear in what the route answers.
    let state = AppState::try_new_in(workspace("unused")).expect("state");
    let input = serde_json::from_value(json!({
        "kind": "github", "label": "Dead", "username": "alice", "token": TOKEN,
        "baseUrl": "http://127.0.0.1:9",
    }))
    .expect("input");
    state
        .forge()
        .fetch(&fluid_core::ForgeRequest::AddAccount(input))
        .await
        .expect("account");
    let app = crate::app(state);
    let (status, body) = write_on(
        &app,
        Method::POST,
        "/api/forge",
        json!({ "kind": "listReviews", "accountId": "acct-gh-1" }),
    )
    .await;
    assert!(
        status.is_client_error() || status.is_server_error(),
        "{status}"
    );
    let text = body.to_string();
    assert!(
        !text.contains(TOKEN) && !text.contains("127.0.0.1"),
        "{text}"
    );
}

#[test]
fn plugin_errors_carry_only_their_message() {
    let error = ForgeError::from(PluginError::new("forge", "forge request failed"));
    assert!(!error.message().contains(TOKEN));
}

fn linked_request(number: u64, state: ForgeReviewState, draft: bool) -> LinkedPullRequest {
    LinkedPullRequest {
        number,
        title: "Open me".into(),
        state,
        draft,
        conflicting: false,
        url: format!("https://github.com/badetitou/fluid/pull/{number}"),
        checks: fluid_core::PullRequestChecks {
            state: ChecksState::None,
            items: Vec::new(),
        },
    }
}

#[tokio::test]
async fn the_offer_names_the_request_that_already_exists() {
    let fake = Fake {
        linked: Some(vec![
            linked_request(4, ForgeReviewState::Closed, false),
            linked_request(6, ForgeReviewState::Open, true),
        ]),
        ..Fake::new()
    };
    let (app, _) = app_with(fake.clone(), "work").await;
    let key = task_in_review(&app, "work").await;
    let (status, offer) = get_on(&app, &format!("/api/tasks/{key}/pull-request")).await;
    assert_eq!(status, StatusCode::OK, "{offer}");
    assert_eq!(
        offer,
        json!({ "provider": "github", "existing": {
            "number": 6, "url": "https://github.com/badetitou/fluid/pull/6", "state": "draft",
        } })
    );
}

#[tokio::test]
async fn the_offer_has_no_request_when_the_branch_has_none() {
    let (app, _) = app_with(Fake::new(), "work").await;
    let key = task_in_review(&app, "work").await;
    let (status, offer) = get_on(&app, &format!("/api/tasks/{key}/pull-request")).await;
    assert_eq!(status, StatusCode::OK, "{offer}");
    assert_eq!(offer, json!({ "provider": "github" }));
}

#[tokio::test]
async fn a_failed_lookup_is_an_error_never_a_missing_request() {
    let fake = Fake {
        linked: None,
        ..Fake::new()
    };
    let (app, _) = app_with(fake, "work").await;
    let key = task_in_review(&app, "work").await;
    let (status, body) = get_on(&app, &format!("/api/tasks/{key}/pull-request")).await;
    assert_eq!(status, StatusCode::BAD_GATEWAY, "{body}");
    assert!(!body.to_string().contains(TOKEN), "{body}");
}
