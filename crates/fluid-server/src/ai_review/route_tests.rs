//! The AI review through the real router, over a git project, with a scripted agent behind the port.

use std::{path::PathBuf, process::Command, sync::Arc, time::Duration};

use axum::{Router, http::Method, http::StatusCode};
use serde_json::{Value, json};

use super::test_agent::{Script, Scripted, assert_read_only, good_answer, project};
use crate::{
    AppState,
    routes::test_support::{get_on, write_on},
};

const RESULT: &str = "/api/analysis/ai-review/findings";

pub(super) fn app_with(agent: &Arc<Scripted>, settings: Value) -> (PathBuf, AppState, Router) {
    let path = project(settings);
    let state = AppState::try_new_in(path.clone()).expect("state");
    *state.inner.ai_review.agent.lock().expect("agent") = Some(agent.clone());
    let app = crate::app(state.clone());
    (path, state, app)
}

pub(super) async fn run(app: &Router) -> (StatusCode, Value) {
    write_on(app, Method::POST, &format!("{RESULT}/run"), json!({})).await
}

#[tokio::test]
async fn the_tab_is_on_demand_and_the_others_are_not() {
    let (_path, _state, app) = app_with(&Scripted::answering(&good_answer()), json!({}));
    let (status, body) = get_on(&app, "/api/review/tabs").await;
    assert_eq!(status, StatusCode::OK);
    let tabs = body["tabs"].as_array().expect("tabs");
    let tab = tabs
        .iter()
        .find(|t| t["id"] == "ai-review-findings")
        .expect("AI review tab");
    assert_eq!(
        (
            tab["title"].as_str(),
            tab["bound"].as_bool(),
            tab["onDemand"].as_bool()
        ),
        (Some("AI review"), Some(true), Some(true))
    );
    assert_eq!(
        tab["binding"],
        json!({ "analysis": "ai-review", "result": "findings" })
    );
    assert!(
        tabs.iter()
            .filter(|t| t["id"] != "ai-review-findings")
            .all(|t| t.get("onDemand").is_none())
    );
}

#[tokio::test]
async fn opening_the_tab_asks_nothing_and_says_where_the_diff_would_go() {
    let agent = Scripted::answering(&good_answer());
    let (_path, _state, app) = app_with(&agent, json!({ "aiReview": { "maxFiles": 7 } }));
    let (status, body) = get_on(&app, RESULT).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["state"], "idle");
    assert_eq!(body["data"]["agent"], "Fake agent (offline)");
    assert_eq!(
        body["data"]["notice"],
        "This sends the diff of the changed files (secret-looking files are left out) to Fake agent (offline). The agent runs in an empty directory with a reduced environment, but its own tools can still read files you can read and your own agent allow-rules apply."
    );
    assert_eq!(
        body["data"]["limits"][0],
        json!({ "label": "Files", "value": "7" })
    );
    assert_eq!(agent.calls(), 0, "no run without a click");
}

#[tokio::test]
async fn a_run_returns_checked_findings_and_the_tab_reopens_from_the_cache() {
    let agent = Scripted::answering(&good_answer());
    let (path, _state, app) = app_with(&agent, json!({}));
    let (status, body) = run(&app).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["state"], "ready");
    let data = &body["data"];
    assert_eq!(
        (
            data["view"].as_str(),
            data["shown"].as_u64(),
            data["total"].as_u64()
        ),
        (Some("findings"), Some(1), Some(1))
    );
    let finding = &data["findings"][0];
    assert_eq!(
        (
            finding["rule"].as_str(),
            finding["path"].as_str(),
            finding["line"].as_u64()
        ),
        (Some("ai-review.correctness"), Some("src/lib.rs"), Some(2))
    );
    assert_eq!(finding["source"], "ai-review");
    assert_ne!(finding["confidence"], "exact");
    assert_eq!(
        data["dropped"],
        json!({ "ungrounded": 0, "unknownRule": 0, "duplicates": 0, "malformed": 0 })
    );
    assert_read_only(&agent.last_request());
    assert!(
        agent
            .last_request()
            .prompt
            .contains("+2: fn b() { todo!() }")
    );

    // Re-opening the tab does not run again: the same change, prompt version and bounds hit the cache.
    for _ in 0..2 {
        let (status, again) = get_on(&app, RESULT).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(again["state"], "ready");
        assert_eq!(again["data"]["findings"][0]["id"], finding["id"]);
    }
    assert_eq!(agent.calls(), 1);

    // A new change is a new question: the old answer is not served for it.
    std::fs::write(
        path.join("src/lib.rs"),
        "fn a() {}\nfn b() { todo!() }\nfn c() {}\nfn e() {}\n",
    )
    .expect("edit");
    let (_, idle) = get_on(&app, RESULT).await;
    assert_eq!(idle["state"], "idle");
    // Asking again is explicit and runs again.
    assert_eq!(run(&app).await.0, StatusCode::OK);
    assert_eq!(agent.calls(), 2);
}

#[tokio::test]
async fn the_budget_in_the_project_settings_bounds_the_answer() {
    let two = r#"{"findings":[
        {"rule":"correctness","path":"src/lib.rs","line":2,"message":"first"},
        {"rule":"security","path":"src/lib.rs","line":4,"message":"second"}]}"#;
    let (_path, _state, app) = app_with(
        &Scripted::answering(two),
        json!({ "aiReview": { "maxFindings": 1 } }),
    );
    let (_, body) = run(&app).await;
    assert_eq!(
        (
            body["data"]["shown"].as_u64(),
            body["data"]["total"].as_u64()
        ),
        (Some(1), Some(2))
    );
}

#[tokio::test]
async fn typed_failures_are_failed_states_with_a_code() {
    let (_path, _state, app) = app_with(&Scripted::answering("not json at all"), json!({}));
    let (status, body) = run(&app).await;
    assert_eq!(
        (
            status,
            body["state"].as_str(),
            body["data"]["code"].as_str()
        ),
        (StatusCode::OK, Some("failed"), Some("unparseable_answer"))
    );

    let agent = Scripted::new(Script::Fail("boom".into()));
    let (_path, _state, app) = app_with(&agent, json!({}));
    assert_eq!(run(&app).await.1["data"]["code"], "agent_unavailable");

    // A clean tree has nothing to review, and the agent is not asked.
    let agent = Scripted::answering(&good_answer());
    let (path, _state, app) = app_with(&agent, json!({}));
    let reset = Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["checkout", "--", "src/lib.rs"])
        .status()
        .expect("git");
    assert!(reset.success());
    assert_eq!(run(&app).await.1["data"]["code"], "no_changes");
    assert_eq!(agent.calls(), 0);
}

#[tokio::test]
async fn without_a_default_agent_the_tab_says_so_and_a_run_is_agent_unavailable() {
    let path = project(json!({}));
    let app = crate::app(AppState::try_new_in(path).expect("state"));
    let (_, body) = get_on(&app, RESULT).await;
    assert_eq!(body["state"], "idle");
    assert_eq!(body["data"]["agent"], Value::Null);
    assert!(
        body["data"]["notice"]
            .as_str()
            .is_some_and(|n| n.contains("No agent can run"))
    );
    assert_eq!(run(&app).await.1["data"]["code"], "agent_unavailable");
}

#[tokio::test]
async fn a_second_run_is_a_409_busy_and_cancel_stops_the_first() {
    let agent = Scripted::new(Script::Hang);
    let (_path, _state, app) = app_with(&agent, json!({}));
    let first = tokio::spawn({
        let app = app.clone();
        async move { run(&app).await }
    });
    for _ in 0..200 {
        if agent.calls() == 1 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(agent.calls(), 1, "the first run reached the agent");
    let (_, running) = get_on(&app, RESULT).await;
    assert_eq!(running["state"], "running");
    let (status, busy) = run(&app).await;
    assert_eq!(
        (status, busy["code"].as_str()),
        (StatusCode::CONFLICT, Some("analysis_busy"))
    );
    assert_eq!(agent.calls(), 1, "the busy run never reached the agent");

    let (status, canceled) =
        write_on(&app, Method::POST, &format!("{RESULT}/cancel"), json!({})).await;
    assert_eq!(
        (status, canceled["canceled"].as_bool()),
        (StatusCode::OK, Some(true))
    );
    let (status, ended) = first.await.expect("first run");
    assert_eq!(
        (
            status,
            ended["state"].as_str(),
            ended["data"]["code"].as_str()
        ),
        (StatusCode::OK, Some("failed"), Some("canceled"))
    );
    assert_eq!(
        get_on(&app, RESULT).await.1["state"],
        "idle",
        "the slot is free again"
    );
    let (_, nothing) = write_on(&app, Method::POST, &format!("{RESULT}/cancel"), json!({})).await;
    assert_eq!(nothing["canceled"], false);
}

#[tokio::test]
async fn only_an_on_demand_analysis_can_be_started() {
    let (_path, _state, app) = app_with(&Scripted::answering(&good_answer()), json!({}));
    let (status, body) = write_on(
        &app,
        Method::POST,
        "/api/analysis/linked-tests/report/run",
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
}

#[tokio::test]
async fn the_findings_flow_through_the_ledger_view_and_the_verify_route_unchanged() {
    let (_path, _state, app) = app_with(&Scripted::answering(&good_answer()), json!({}));
    let (_, ran) = run(&app).await;
    let answer = ran["data"].clone();
    let id = answer["findings"][0]["id"].clone();

    let (status, view) = write_on(
        &app,
        Method::POST,
        "/api/review/ledger/view",
        answer.clone(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{view}");
    assert_eq!(
        (view["shown"].as_u64(), view["total"].as_u64()),
        (Some(1), Some(1))
    );
    assert_eq!(view["findings"][0]["id"], id);
    assert_eq!(view["rules"][0]["rule"], "ai-review.correctness");
    assert_eq!(view["rules"][0]["feedback"]["probation"], "active");

    let (status, verified) = write_on(
        &app,
        Method::POST,
        "/api/review/verify",
        json!({ "answer": answer }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{verified}");
    assert_eq!(verified["results"][0]["id"], id);
    assert_ne!(
        verified["results"][0]["state"], "verified",
        "agent agreement is not evidence"
    );
}
