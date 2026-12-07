use crate::routes::review_state::tests::repo_with_branch;
use crate::routes::test_support::{get_on, write_on};
use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

fn record(id: &str, rule: &str, key: &str, verdict: &str) -> Value {
    json!({ "op": "record", "findingId": id, "rule": rule, "repeatKey": key, "verdict": verdict })
}

fn finding(id: &str, path: &str, rule: &str, key: &str) -> Value {
    json!({
        "id": id, "path": path, "side": "new", "line": 1, "kind": "chip", "label": "l",
        "confidence": "likely", "approximate": false, "source": "agent",
        "rule": rule, "ruleSummary": "s", "state": "grounded", "repeatKey": key,
    })
}

#[tokio::test]
async fn feedback_is_stamped_stored_and_probation_follows_the_rate() {
    let path = repo_with_branch();
    let app = crate::app(crate::AppState::try_new_in(path.clone()).expect("state"));
    let uri = "/api/review/ledger";

    let (status, body) = get_on(&app, uri).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["revision"], 0);
    assert_eq!(body["blindFirst"], false);

    let ops: Vec<Value> = (0..5)
        .map(|n| {
            record(
                &format!("f{n}"),
                "agent.style",
                &format!("k{n}"),
                "notUseful",
            )
        })
        .collect();
    let (status, body) = write_on(
        &app,
        Method::PUT,
        uri,
        json!({ "ifRevision": 0, "ops": ops }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["revision"], 1);
    assert_eq!(body["rules"][0]["probation"], "probation");
    assert!(body["entries"][0]["at"].is_string());
    assert!(path.join(".fluid-coding/ledger/feedback.json").exists());

    let stale = json!({ "ifRevision": 0, "ops": [{ "op": "setBlindFirst", "on": true }] });
    let (status, body) = write_on(&app, Method::PUT, uri, stale).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(body["code"], "revision_conflict");
    assert_eq!(body["state"]["revision"], 1);

    let bad = json!({ "ops": [record("f", "", "k", "useful")] });
    let (status, body) = write_on(&app, Method::PUT, uri, bad).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
}

#[tokio::test]
async fn blind_first_reads_the_review_marks_of_the_store() {
    let path = repo_with_branch();
    let app = crate::app(crate::AppState::try_new_in(path).expect("state"));
    let select = json!({ "branch": "1-first-task" });
    let (status, body) = write_on(&app, Method::POST, "/api/review", select).await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let on = json!({ "ops": [{ "op": "setBlindFirst", "on": true }] });
    let (status, body) = write_on(&app, Method::PUT, "/api/review/ledger", on).await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let answer = json!({
        "view": "findings", "scope": "s", "shown": 2, "total": 2, "rules": [],
        "findings": [finding("1", "a.txt", "x.r", "k1"), finding("2", "new.txt", "x.r", "k2")],
    });
    let view = "/api/review/ledger/view";
    let (status, body) = write_on(&app, Method::POST, view, answer.clone()).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["shown"], 0);
    assert_eq!(body["withheld"].as_array().map(Vec::len), Some(2));

    let mark = json!({ "ops": [{ "op": "mark", "path": "a.txt", "kind": "viewed" }] });
    let (status, body) = write_on(&app, Method::PUT, "/api/review/state", mark).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (_, body) = write_on(&app, Method::POST, view, answer).await;
    assert_eq!(body["shown"], 1, "{body}");
    assert_eq!(body["findings"][0]["id"], "1");
    assert_eq!(body["withheld"][0]["path"], "new.txt");
}

#[tokio::test]
async fn a_newer_ledger_version_is_a_409_with_its_code() {
    let path = repo_with_branch();
    let file = path.join(".fluid-coding/ledger/feedback.json");
    std::fs::create_dir_all(file.parent().expect("dir")).expect("dir");
    std::fs::write(&file, r#"{"version":9,"revision":0,"entries":{}}"#).expect("write");
    let app = crate::app(crate::AppState::try_new_in(path).expect("state"));
    let (status, body) = get_on(&app, "/api/review/ledger").await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(body["code"], "ledger_unsupported");
}
