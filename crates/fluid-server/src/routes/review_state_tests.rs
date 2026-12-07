use crate::routes::test_support::{get, get_on, write_on};
use axum::http::{Method, StatusCode};
use serde_json::{Value, json};
use std::{
    fs,
    path::PathBuf,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

const FIXTURE: &str = include_str!("../../../../fixtures/contracts/review-state.json");

/// A configured repo on `main` with a `1-first-task` branch that edits `a.txt` and adds `new.txt`.
pub(in crate::routes) fn repo_with_branch() -> PathBuf {
    repo_of(
        &[("a.txt", "one\n")],
        &[("a.txt", "two\n"), ("new.txt", "fresh\n")],
    )
}

/// The same repo shape with the given files on `main` and the given files rewritten on the branch.
fn repo_of(on_main: &[(&str, &str)], on_branch: &[(&str, &str)]) -> PathBuf {
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path =
        std::env::temp_dir().join(format!("fluid-rstate-{nanos}-{}-{seq}", std::process::id()));
    fs::create_dir_all(path.join(".fluid-coding")).expect("config dir");
    let manifest = json!({
        "version": 1, "id": "rstate-one", "name": "Rstate",
        "repos": [{ "key": "app", "path": "." }],
    });
    fs::write(
        path.join(".fluid-coding/project.json"),
        manifest.to_string(),
    )
    .expect("manifest");
    for (name, text) in on_main {
        let target = path.join(name);
        fs::create_dir_all(target.parent().expect("dir")).expect("dir");
        fs::write(target, text).expect("source");
    }
    let git = |args: &[&str]| {
        let status = Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(args)
            .status()
            .expect("git");
        assert!(status.success(), "git {args:?} failed");
    };
    git(&["init", "-q", "-b", "main"]);
    for (name, _) in on_main {
        git(&["add", name]);
    }
    git(&["commit", "-q", "-m", "init"]);
    git(&["checkout", "-q", "-b", "1-first-task"]);
    for (name, text) in on_branch {
        let target = path.join(name);
        fs::create_dir_all(target.parent().expect("dir")).expect("dir");
        fs::write(target, text).expect("edit");
        git(&["add", name]);
    }
    git(&["commit", "-q", "-m", "agent work"]);
    git(&["checkout", "-q", "main"]);
    path
}

fn file<'a>(body: &'a Value, path: &str) -> &'a Value {
    body["files"]
        .as_array()
        .and_then(|files| files.iter().find(|file| file["path"] == path))
        .unwrap_or_else(|| panic!("{path} in {body}"))
}

#[tokio::test]
async fn without_a_review_target_both_routes_answer_409() {
    let (status, body) = get("/api/review/state").await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(body["code"], "no_review_target");
    let app = crate::routes::test_support::app();
    let (status, body) =
        write_on(&app, Method::PUT, "/api/review/state", json!({ "ops": [] })).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(body["code"], "no_review_target");
}

#[tokio::test]
async fn marks_are_stamped_by_the_server_and_follow_the_file() {
    let path = repo_with_branch();
    let app = crate::app(crate::AppState::try_new_in(path.clone()).expect("state"));
    let uri = "/api/review/state";
    let select = json!({ "branch": "1-first-task" });
    let (status, body) = write_on(&app, Method::POST, "/api/review", select).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let worktree = PathBuf::from(body["active"]["path"].as_str().expect("path"));

    let (status, state) = get_on(&app, uri).await;
    assert_eq!(status, StatusCode::OK, "{state}");
    assert_eq!(state["key"]["branch"], "1-first-task");
    assert_eq!(state["key"]["base"], "main");
    assert_eq!(state["key"]["project"], "rstate-one");
    assert_eq!(state["revision"], 0);
    assert_eq!(state["totals"]["files"], 2, "{state}");
    assert_eq!(state["totals"]["unviewed"], 2);

    let ops = json!({ "ifRevision": 0, "ops": [
        { "op": "mark", "path": "a.txt", "kind": "viewed" },
        { "op": "mark", "path": "new.txt", "kind": "skimmed" },
    ]});
    let (status, state) = write_on(&app, Method::PUT, uri, ops).await;
    assert_eq!(status, StatusCode::OK, "{state}");
    assert_eq!(state["revision"], 1);
    assert_eq!(file(&state, "a.txt")["status"], "viewed");
    assert_eq!(file(&state, "new.txt")["status"], "skimmed");
    assert!(file(&state, "a.txt")["markedAt"].is_string());
    assert!(
        file(&state, "a.txt")["headAtMark"]
            .as_str()
            .is_some_and(|h| h.len() == 40)
    );
    assert_eq!(
        state["rollups"],
        Value::Null,
        "no Model is ready in this test"
    );

    // The file is on disk under the project root, not in the worktree.
    let stored = fs::read_dir(path.join(".fluid-coding/reviews"))
        .expect("reviews dir")
        .count();
    assert_eq!(stored, 1);

    // A stale revision is refused with the current state in the body.
    let stale = json!({ "ifRevision": 0, "ops": [{ "op": "clear", "path": "a.txt" }] });
    let (status, body) = write_on(&app, Method::PUT, uri, stale).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(body["code"], "revision_conflict");
    assert_eq!(body["state"]["revision"], 1);

    // Editing the file reads `changed`; the mark is kept, with its kind.
    fs::write(worktree.join("a.txt"), "three\n").expect("edit");
    let (_, state) = get_on(&app, uri).await;
    assert_eq!(file(&state, "a.txt")["status"], "changed");
    assert_eq!(file(&state, "a.txt")["kind"], "viewed");

    // A mark outside the change set refuses the whole batch.
    let outside = json!({ "ops": [
        { "op": "clear", "path": "a.txt" },
        { "op": "mark", "path": "nope.txt", "kind": "viewed" },
    ]});
    let (status, body) = write_on(&app, Method::PUT, uri, outside).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["code"], "path_not_in_change");
    let (_, state) = get_on(&app, uri).await;
    assert_eq!(
        file(&state, "a.txt")["status"],
        "changed",
        "nothing was applied"
    );

    // An empty batch does not bump the revision; clear is explicit.
    let (_, state) = write_on(&app, Method::PUT, uri, json!({ "ops": [] })).await;
    assert_eq!(state["revision"], 1);
    let clear = json!({ "ops": [{ "op": "clear", "path": "a.txt" }] });
    let (_, state) = write_on(&app, Method::PUT, uri, clear).await;
    assert_eq!(state["revision"], 2);
    assert_eq!(file(&state, "a.txt")["status"], "unviewed");
    fs::remove_dir_all(path).expect("cleanup");
}

#[tokio::test]
async fn two_puts_with_the_same_revision_give_one_success_and_one_conflict() {
    let path = repo_with_branch();
    let app = crate::app(crate::AppState::try_new_in(path.clone()).expect("state"));
    let select = json!({ "branch": "1-first-task" });
    write_on(&app, Method::POST, "/api/review", select).await;
    let put = |name: &'static str| {
        let app = app.clone();
        async move {
            let ops = [json!({ "op": "mark", "path": name, "kind": "viewed" })];
            let body = json!({ "ifRevision": 0, "ops": ops });
            write_on(&app, Method::PUT, "/api/review/state", body)
                .await
                .0
        }
    };
    let (first, second) = tokio::join!(put("a.txt"), put("new.txt"));
    let mut statuses = [first, second];
    statuses.sort();
    assert_eq!(statuses, [StatusCode::OK, StatusCode::CONFLICT]);
    let (_, state) = get_on(&app, "/api/review/state").await;
    assert_eq!(state["revision"], 1);
    fs::remove_dir_all(path).expect("cleanup");
}

const MANIFEST: &str = "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n";
const LIB_V1: &str =
    "pub struct Alpha;\n\nimpl Alpha {\n    pub fn run(&self) -> u32 {\n        1\n    }\n}\n";
const LIB_V2: &str =
    "pub struct Alpha(u32);\n\nimpl Alpha {\n    pub fn run(&self) -> u32 {\n        2\n    }\n}\n";

#[tokio::test]
async fn rollups_wait_for_structure_then_count_entities_of_marked_files() {
    let path = repo_of(
        &[("Cargo.toml", MANIFEST), ("src/lib.rs", LIB_V1)],
        &[("src/lib.rs", LIB_V2)],
    );
    let app = crate::app(crate::AppState::try_new_in(path.clone()).expect("state"));
    let select = json!({ "branch": "1-first-task" });
    write_on(&app, Method::POST, "/api/review", select).await;
    let uri = "/api/review/state";
    let mark = json!({ "ops": [{ "op": "mark", "path": "src/lib.rs", "kind": "viewed" }] });
    let (status, state) = write_on(&app, Method::PUT, uri, mark).await;
    assert_eq!(status, StatusCode::OK, "{state}");
    // Nothing asked Structure yet: the state never waits for it.
    assert_eq!(state["rollups"], Value::Null, "{state}");

    let mut ready = false;
    for _ in 0..300 {
        let (_, matrix) = get_on(&app, "/api/structure/matrix").await;
        if matrix["state"] == "ready" {
            ready = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert!(ready, "the Model never became ready");
    let (_, state) = get_on(&app, uri).await;
    let cells = state["rollups"]["cells"]
        .as_array()
        .unwrap_or_else(|| panic!("{state}"));
    // Entity paths share the change-set root, so the viewed file's entities count as viewed.
    assert!(
        cells
            .iter()
            .any(|cell| cell["total"].as_u64() >= Some(1) && cell["viewed"] == cell["total"]),
        "{state}"
    );
    let layers = state["rollups"]["layers"].as_array();
    assert!(layers.is_some_and(|layers| !layers.is_empty()));
    fs::remove_dir_all(path).expect("cleanup");
}

#[test]
fn the_shared_fixture_is_a_valid_response() {
    let response: fluid_core::ReviewStateResponse = serde_json::from_str(FIXTURE).expect("fixture");
    assert_eq!(response.version, 1);
    assert!(response.rollups.is_none());
}

#[tokio::test]
async fn analysis_gets_the_review_state_of_the_target_and_none_without_one() {
    use fluid_core::ReviewStatus;
    let path = repo_with_branch();
    let state = crate::AppState::try_new_in(path).expect("state");
    assert_eq!(super::for_analysis(&state).await, None);

    let app = crate::app(state.clone());
    let select = json!({ "branch": "1-first-task" });
    write_on(&app, Method::POST, "/api/review", select).await;
    let mark = json!({ "ops": [{ "op": "mark", "path": "a.txt", "kind": "viewed" }] });
    write_on(&app, Method::PUT, "/api/review/state", mark).await;

    let review = super::for_analysis(&state).await.expect("review state");
    assert_eq!(review.revision, 1);
    assert_eq!((review.totals.files, review.totals.viewed), (2, 1));
    let status = |name: &str| {
        review
            .files
            .iter()
            .find(|f| f.path == name)
            .map(|f| f.status)
    };
    assert_eq!(status("a.txt"), Some(ReviewStatus::Viewed));
    assert_eq!(status("new.txt"), Some(ReviewStatus::Unviewed));
}
