use super::edit_test_support::{Sandbox, call, proposal, write_project};
use crate::AppState;
use axum::{
    Router,
    http::{Method, StatusCode},
};
use fluid_core::{AgentRequest, AgentResponse, PatchProposal, TrustMode};
use serde_json::{Value, json};

#[tokio::test]
async fn propose_apply_and_restore_a_patch() {
    let workspace = Sandbox::new("round-trip");
    let file = workspace.0.join("src/hello.txt");
    std::fs::create_dir_all(file.parent().expect("parent")).expect("directory");
    std::fs::write(&file, "one\ntwo\n").expect("seed file");
    let state = AppState::try_new_in(workspace.0.clone()).expect("state");
    let router = Router::new().nest("/api", crate::routes::api(state));

    let (status, proposed) = call(
        &router,
        Method::POST,
        "/api/edits/propose",
        proposal("src/hello.txt", "two", "TWO"),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let id = proposed["id"].as_str().expect("id");
    assert_eq!(id, "edit-1");
    assert_eq!(std::fs::read_to_string(&file).expect("read"), "one\ntwo\n");
    let (_, now) = call(&router, Method::GET, "/api/now", Value::Null).await;
    assert_eq!(now["toReview"]["patches"]["count"], 1, "proposed");

    let (status, applied) = call(
        &router,
        Method::POST,
        &format!("/api/edits/{id}/apply"),
        json!({ "trust": "edit" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let checkpoint = applied["checkpointId"].as_str().expect("checkpoint id");
    assert_eq!(applied["files"][0], "src/hello.txt");
    assert_eq!(std::fs::read_to_string(&file).expect("read"), "one\nTWO\n");
    let (_, now) = call(&router, Method::GET, "/api/now", Value::Null).await;
    assert_eq!(now["toReview"]["patches"]["count"], 0, "applied");

    let (status, checkpoints) = call(&router, Method::GET, "/api/checkpoints", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(checkpoints.as_array().expect("checkpoints").len(), 1);
    assert_eq!(checkpoints[0]["id"], checkpoint);

    let (status, restored) = call(
        &router,
        Method::POST,
        &format!("/api/checkpoints/{checkpoint}/restore"),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(restored["restored"][0], "src/hello.txt");
    assert_eq!(std::fs::read_to_string(&file).expect("read"), "one\ntwo\n");
    let (_, now) = call(&router, Method::GET, "/api/now", Value::Null).await;
    assert_eq!(now["toReview"]["patches"]["count"], 1, "restored");
}

#[tokio::test]
async fn proposes_applies_and_restores_across_repositories() {
    let workspace = Sandbox::new("multi-repo");
    write_project(
        &workspace.0,
        json!([
            { "key": "web", "path": "apps/web" },
            { "key": "core", "path": "crates/core" }
        ]),
        "web",
    );
    let web = workspace.0.join("apps/web/src/a.txt");
    let core = workspace.0.join("crates/core/lib/b.txt");
    for file in [&web, &core] {
        std::fs::create_dir_all(file.parent().expect("parent")).expect("directory");
        std::fs::write(file, "one\ntwo\n").expect("seed file");
    }
    let state = AppState::try_new_in(workspace.0.clone()).expect("state");
    let router = Router::new().nest("/api", crate::routes::api(state));

    let mut web_proposal = proposal("src/a.txt", "two", "TWO");
    let mut core_patch = proposal("lib/b.txt", "two", "TWO")["files"][0].clone();
    core_patch["repo"] = json!("core");
    web_proposal["files"]
        .as_array_mut()
        .expect("files")
        .push(core_patch);
    let (status, proposed) = call(&router, Method::POST, "/api/edits/propose", web_proposal).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(proposed["files"][0]["repo"], "web");
    assert_eq!(proposed["files"][1]["repo"], "core");
    let id = proposed["id"].as_str().expect("id");

    let (status, applied) = call(
        &router,
        Method::POST,
        &format!("/api/edits/{id}/apply"),
        json!({ "trust": "edit" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(applied["repos"]["src/a.txt"], "web");
    assert_eq!(applied["repos"]["lib/b.txt"], "core");
    assert_eq!(std::fs::read_to_string(&web).expect("web"), "one\nTWO\n");
    assert_eq!(std::fs::read_to_string(&core).expect("core"), "one\nTWO\n");
    let checkpoint = applied["checkpointId"].as_str().expect("checkpoint id");

    let (status, list) = call(&router, Method::GET, "/api/checkpoints", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list[0]["fileRepos"]["lib/b.txt"], "core");

    let (status, restored) = call(
        &router,
        Method::POST,
        &format!("/api/checkpoints/{checkpoint}/restore"),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(restored["repos"]["lib/b.txt"], "core");
    assert_eq!(std::fs::read_to_string(&web).expect("web"), "one\ntwo\n");
    assert_eq!(std::fs::read_to_string(&core).expect("core"), "one\ntwo\n");
}

#[tokio::test]
async fn task_patches_apply_and_restore_in_their_worktree() {
    let workspace = Sandbox::new("task-worktree");
    write_project(
        &workspace.0,
        json!([{ "key": "app", "path": "apps/app" }]),
        "app",
    );
    let repo = workspace.0.join("apps/app");
    let main = repo.join("src/hello.txt");
    let worktree = repo.join(".fluid-coding/worktrees/local-12");
    let worktree_file = worktree.join("src/hello.txt");
    for file in [&main, &worktree_file] {
        std::fs::create_dir_all(file.parent().expect("parent")).expect("directory");
        std::fs::write(file, "one\ntwo\n").expect("seed file");
    }
    let state = AppState::try_new_in(workspace.0.clone()).expect("state");
    let router = Router::new().nest("/api", crate::routes::api(state.clone()));
    let request = AgentRequest {
        model: None,
        attachments: Vec::new(),
        team: None,
        conversation_id: None,
        task_key: "local:12".into(),
        prompt: "Work in the task worktree".into(),
        trust: TrustMode::Propose,
        files: Vec::new(),
        brief: None,
    };
    let proposal: PatchProposal =
        serde_json::from_value(proposal("src/hello.txt", "two", "TWO")).expect("proposal");
    let mut response = AgentResponse {
        agent: "fluid".into(),
        session: "session-1".into(),
        patches: vec![proposal],
        messages: Vec::new(),
        narrative: None,
    };
    crate::agents::record_run(
        &state,
        "fluid",
        &request,
        &mut response,
        Some(worktree.clone()),
    )
    .await
    .expect("record run");
    let id = response.patches[0].id.clone();

    let (status, applied) = call(
        &router,
        Method::POST,
        &format!("/api/edits/{id}/apply"),
        json!({ "trust": "edit" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{applied}");
    assert_eq!(
        std::fs::read_to_string(&worktree_file).expect("worktree file"),
        "one\nTWO\n"
    );
    assert_eq!(
        std::fs::read_to_string(&main).expect("main file"),
        "one\ntwo\n"
    );

    let checkpoint = applied["checkpointId"].as_str().expect("checkpoint");
    let (status, _) = call(
        &router,
        Method::POST,
        &format!("/api/checkpoints/{checkpoint}/restore"),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        std::fs::read_to_string(&worktree_file).expect("restored worktree"),
        "one\ntwo\n"
    );
}

#[tokio::test]
async fn full_replacement_creates_a_file_and_a_checkpoint() {
    let workspace = Sandbox::new("full");
    let state = AppState::try_new_in(workspace.0.clone()).expect("state");
    let router = Router::new().nest("/api", crate::routes::api(state));
    let proposal = json!({
        "id": "",
        "taskKey": "local:13",
        "summary": "Add a new note",
        "files": [{
            "path": "notes/new.txt",
            "hunks": [],
            "after": "first\nsecond\n",
        }],
    });
    let (status, proposed) = call(&router, Method::POST, "/api/edits/propose", proposal).await;
    assert_eq!(status, StatusCode::OK);
    let id = proposed["id"].as_str().expect("id");
    let (status, applied) = call(
        &router,
        Method::POST,
        &format!("/api/edits/{id}/apply"),
        json!({ "trust": "auto" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let file = workspace.0.join("notes/new.txt");
    assert_eq!(
        std::fs::read_to_string(&file).expect("new file"),
        "first\nsecond\n"
    );
    let checkpoint = applied["checkpointId"].as_str().expect("checkpoint id");
    let (status, restored) = call(
        &router,
        Method::POST,
        &format!("/api/checkpoints/{checkpoint}/restore"),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(restored["restored"][0], "notes/new.txt");
    assert_eq!(std::fs::read_to_string(&file).expect("restored file"), "");
}
