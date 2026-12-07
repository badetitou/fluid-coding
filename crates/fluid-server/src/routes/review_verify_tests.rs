use std::{fs, path::Path, process::Command};

use axum::{
    body::Body,
    http::{Method, Request, StatusCode},
};
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::routes::review_state::tests::repo_with_branch;
use crate::routes::test_support::write_on;
use crate::verify::{AgentFuture, AgentSource};
use fluid_core::{AgentPort, AgentRequest, AgentResponse, PluginError, PluginManifest};
use std::{pin::Pin, sync::Arc};

const URI: &str = "/api/review/verify";

fn finding(id: &str) -> Value {
    json!({
        "id": id, "path": "a.txt", "side": "new", "line": 1, "kind": "chip", "label": "l",
        "confidence": "likely", "approximate": false, "source": "agent",
        "rule": "agent.correctness", "ruleSummary": "s", "state": "unverified", "repeatKey": id,
    })
}

fn answer(ids: &[&str]) -> Value {
    let findings: Vec<Value> = ids.iter().map(|id| finding(id)).collect();
    json!({
        "view": "findings", "scope": "s", "shown": ids.len(), "total": ids.len(),
        "rules": [], "findings": findings,
    })
}

/// A repo whose project config carries the given `settings.verification`.
fn app_with(verification: Option<Value>) -> (std::path::PathBuf, axum::Router) {
    let path = repo_with_branch();
    let mut settings = json!({});
    if let Some(verification) = verification {
        settings["verification"] = verification;
    }
    let manifest = json!({
        "version": 1, "id": "verify-one", "name": "Verify",
        "repos": [{ "key": "app", "path": "." }], "settings": settings,
    });
    fs::write(
        path.join(".fluid-coding/project.json"),
        manifest.to_string(),
    )
    .expect("manifest");
    let app = crate::app(crate::AppState::try_new_in(path.clone()).expect("state"));
    (path, app)
}

fn worktrees(path: &Path) -> usize {
    let out = Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["worktree", "list"])
        .output()
        .expect("git");
    String::from_utf8_lossy(&out.stdout).lines().count()
}

#[tokio::test]
async fn without_a_test_command_every_attempt_says_so_and_the_ledger_is_untouched() {
    let (path, app) = app_with(None);
    let body = json!({ "answer": answer(&["f1", "f2"]) });
    let (status, body) = write_on(&app, Method::POST, URI, body).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["budget"]["maxFindings"], 5);
    let results = body["results"].as_array().expect("results");
    assert_eq!(results.len(), 2);
    for result in results {
        assert_eq!(result["error"]["code"], "no_test_command", "{result}");
        assert_ne!(result["state"], "verified");
    }
    assert!(
        !path.join(".fluid-coding/ledger").exists(),
        "the ledger is not written"
    );
    assert_eq!(worktrees(&path), 1);
}

#[tokio::test]
async fn an_unknown_agent_is_a_typed_error_and_leaves_no_worktree() {
    let verification = json!({ "testCommand": ["sh", "-c", "exit 0"], "agent": "no-such-agent" });
    let (path, app) = app_with(Some(verification));
    let (status, body) = write_on(
        &app,
        Method::POST,
        URI,
        json!({ "answer": answer(&["f1"]) }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body["results"][0]["error"]["code"], "agent_unavailable",
        "{body}"
    );
    assert_eq!(body["attempted"], 1);
    assert_eq!(worktrees(&path), 1, "scratch worktrees are gone");
    assert!(
        !path
            .join(".fluid-coding/verify")
            .read_dir()
            .is_ok_and(|mut d| d.next().is_some())
    );
}

#[tokio::test]
async fn an_agent_that_writes_no_test_proves_nothing_and_the_budget_bounds_the_run() {
    let verification = json!({
        "testCommand": ["sh", "-c", "exit 0"], "agent": "fake", "maxFindings": 1,
    });
    let (path, app) = app_with(Some(verification));
    let body = json!({ "answer": answer(&["f1", "f2"]) });
    let (status, body) = write_on(&app, Method::POST, URI, body).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["budget"]["maxFindings"], 1);
    assert_eq!(body["attempted"], 1);
    let first = &body["results"][0];
    assert!(
        first["reason"]
            .as_str()
            .is_some_and(|r| r.contains("wrote no test")),
        "{first}"
    );
    assert_ne!(first["state"], "verified");
    assert_eq!(body["results"][1]["attempted"], false);
    assert_eq!(worktrees(&path), 1);
    let status = Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["status", "--porcelain", "--", "a.txt", "new.txt"])
        .output()
        .expect("git");
    assert!(status.stdout.is_empty(), "the user's checkout is untouched");
}

#[tokio::test]
async fn the_request_cannot_carry_a_command_and_refuses_unknown_ids() {
    let (_path, app) = app_with(Some(json!({ "testCommand": ["sh", "-c", "exit 0"] })));
    let mut hostile = json!({ "answer": answer(&["f1"]) });
    hostile["testCommand"] = json!(["sh", "-c", "touch /tmp/pwned"]);
    let response = app
        .clone()
        .oneshot(
            Request::post(URI)
                .header("content-type", "application/json")
                .body(Body::from(hostile.to_string()))
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);

    let mut unknown = json!({ "answer": answer(&["f1"]) });
    unknown["findingIds"] = json!(["nope"]);
    let (status, body) = write_on(&app, Method::POST, URI, unknown).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["code"], "invalid_verify_request");
}

#[tokio::test]
async fn a_second_run_on_the_same_project_is_a_409_verification_busy() {
    let slow = json!({ "testCommand": ["sh", "-c", "sleep 2"], "agent": "fake" });
    let (_path, app) = app_with(Some(slow));
    let body = json!({ "answer": answer(&["f1"]) });
    let (first, second) = tokio::join!(
        write_on(&app, Method::POST, URI, body.clone()),
        write_on(&app, Method::POST, URI, body),
    );
    let mut statuses = [first.0, second.0];
    statuses.sort();
    assert_eq!(statuses, [StatusCode::OK, StatusCode::CONFLICT]);
    let busy = if first.0 == StatusCode::CONFLICT {
        first.1
    } else {
        second.1
    };
    assert_eq!(busy["code"], "verification_busy");
}

/// Writes a test file into its worktree, like an agent with edit access would.
struct Writer(std::path::PathBuf);

impl AgentPort for Writer {
    fn manifest(&self) -> PluginManifest {
        crate::agents::FakeAgent.manifest()
    }

    fn run<'a>(
        &'a self,
        _request: &'a AgentRequest,
    ) -> Pin<Box<dyn std::future::Future<Output = Result<AgentResponse, PluginError>> + Send + 'a>>
    {
        Box::pin(async move {
            fs::create_dir_all(self.0.join("tests")).expect("dir");
            fs::write(self.0.join("tests/f_test.sh"), "grep -q one a.txt\n").expect("test");
            Ok(AgentResponse {
                agent: "fake".into(),
                session: "s".into(),
                patches: Vec::new(),
                messages: Vec::new(),
                narrative: None,
            })
        })
    }
}

struct Writers;

impl AgentSource for Writers {
    fn agent_in<'a>(&'a self, worktree: &'a Path) -> AgentFuture<'a> {
        Box::pin(async move { Ok(Arc::new(Writer(worktree.to_path_buf())) as Arc<dyn AgentPort>) })
    }
}

#[tokio::test]
async fn the_route_reaches_verified_for_a_test_that_fails_on_the_branch_and_passes_on_the_base() {
    let suite = "for f in tests/*_test.sh; do [ -e \"$f\" ] || continue; sh \"$f\" || exit 1; done";
    let (path, _) = app_with(Some(json!({ "testCommand": ["sh", "-c", suite] })));
    // Review the branch: a.txt is `two` there and `one` on main, so `grep -q one a.txt` separates them.
    let state = crate::AppState::try_new_in(path.clone()).expect("state");
    let review = crate::routes::test_support::app_for(&state);
    let (status, _) = write_on(
        &review,
        Method::POST,
        "/api/review",
        json!({ "branch": "1-first-task" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let request: fluid_core::VerifyRequest =
        serde_json::from_value(json!({ "answer": answer(&["f1"]) })).expect("request");
    let response = super::respond(&state, request, Some(&Writers), &state.inner.verify_gate)
        .await
        .expect("verified run");
    assert_eq!(
        serde_json::to_value(response.results[0].state).expect("state"),
        "verified",
        "{}",
        response.results[0].reason
    );
    assert!(response.results[0].reason.contains("tests/f_test.sh"));
    assert_eq!(
        worktrees(&path),
        2,
        "main plus the reviewed branch worktree; no scratch left"
    );
    assert!(!path.join(".fluid-coding/ledger").exists());
}

#[tokio::test]
async fn the_global_bound_answers_409_before_any_work() {
    let (path, _) = app_with(Some(json!({ "testCommand": ["sh", "-c", "exit 0"] })));
    let state = crate::AppState::try_new_in(path.clone()).expect("state");
    let request: fluid_core::VerifyRequest =
        serde_json::from_value(json!({ "answer": answer(&["f1"]) })).expect("request");
    let full = tokio::sync::Semaphore::new(0);
    let error = super::respond(&state, request, Some(&Writers), &full)
        .await
        .expect_err("no slot");
    assert_eq!(
        axum::response::IntoResponse::into_response(error).status(),
        StatusCode::CONFLICT
    );
    assert!(
        !path.join(".fluid-coding/verify").exists(),
        "nothing was started"
    );
}
