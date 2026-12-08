//! What keeps an AI review run contained (#319 security review): the agent runs in an empty directory
//! that is removed however the run ends, secret-looking files are never sent, the cache distinguishes
//! projects and agents, and a cancel reaches only the active project's run. Fake agent only.

use std::{fs, path::Path, process::Command, time::Duration};

use axum::http::{Method, StatusCode};
use serde_json::json;

use super::{
    inputs::Inputs,
    route_tests::{app_with, run},
    test_agent::{Script, Scripted, good_answer},
};
use crate::routes::test_support::{get_on, write_on};

const RESULT: &str = "/api/analysis/ai-review/findings";

async fn until_asked(agent: &Scripted) {
    for _ in 0..300 {
        if agent.calls() == 1 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the run never reached the agent");
}

#[tokio::test]
async fn the_agent_runs_in_an_empty_directory_outside_the_project_that_is_gone_after_the_run() {
    let agent = Scripted::new(Script::Hang);
    let (project, state, app) = app_with(&agent, json!({}));
    let first = tokio::spawn({
        let app = app.clone();
        async move { run(&app).await }
    });
    until_asked(&agent).await;
    let dir = state.inner.ai_review.scratch_dirs.lock().expect("dirs")[0].clone();
    assert!(dir.is_dir(), "it exists while the agent runs");
    assert_eq!(
        fs::read_dir(&dir).expect("read").count(),
        0,
        "and it is empty"
    );
    assert!(!dir.starts_with(&project) && !project.starts_with(&dir));
    assert!(
        dir.ancestors().all(|up| !up.join(".git").exists()),
        "no repository above it for the agent to find"
    );
    write_on(&app, Method::POST, &format!("{RESULT}/cancel"), json!({})).await;
    assert_eq!(first.await.expect("run").1["data"]["code"], "canceled");
    assert!(!dir.exists(), "removed after a cancel");
}

#[tokio::test]
async fn the_directory_is_removed_after_an_answer_a_failure_and_a_timeout() {
    for (script, settings) in [
        (Script::Answer(good_answer()), json!({})),
        (Script::Fail("boom".into()), json!({})),
        (Script::Hang, json!({ "aiReview": { "timeoutSecs": 1 } })),
    ] {
        let agent = Scripted::new(script);
        let (_project, state, app) = app_with(&agent, settings);
        run(&app).await;
        let dirs = state
            .inner
            .ai_review
            .scratch_dirs
            .lock()
            .expect("dirs")
            .clone();
        assert_eq!(dirs.len(), 1);
        assert!(!dirs[0].exists(), "{:?} is still there", dirs[0]);
    }
}

fn commit_secret(project: &Path) {
    let git = |args: &[&str]| {
        let done = Command::new("git")
            .arg("-C")
            .arg(project)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(args)
            .status()
            .expect("git");
        assert!(done.success(), "git {args:?}");
    };
    fs::create_dir_all(project.join("config")).expect("dir");
    fs::write(project.join("config/.env"), "TOKEN=hunter1\n").expect("env");
    git(&["add", "config/.env"]);
    git(&["commit", "-q", "-m", "env"]);
    fs::write(project.join("config/.env"), "TOKEN=hunter2-SECRET\n").expect("edit env");
}

#[tokio::test]
async fn a_changed_secret_looking_file_is_never_sent_and_the_answer_counts_it() {
    let agent = Scripted::answering(&good_answer());
    let (project, _state, app) = app_with(&agent, json!({}));
    commit_secret(&project);
    let (status, body) = run(&app).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let prompt = agent.last_request().prompt;
    assert!(
        prompt.contains("src/lib.rs"),
        "the ordinary file is still reviewed"
    );
    for leaked in ["hunter", "SECRET", ".env", "config/"] {
        assert!(!prompt.contains(leaked), "{leaked} reached the agent");
    }
    let scope = body["data"]["scope"].as_str().expect("scope");
    assert!(scope.contains("1 secret-looking file left out"), "{scope}");
}

#[tokio::test]
async fn a_changed_model_or_command_is_a_new_question_for_the_cache() {
    let agent = Scripted::answering(&good_answer());
    let (_project, state, app) = app_with(&agent, json!({}));
    run(&app).await;
    assert_eq!(get_on(&app, RESULT).await.1["state"], "ready", "cached");
    let mut settings = crate::settings::read(&state.inner.settings_path);
    settings
        .model_choices
        .insert("claude".into(), "some-other-model".into());
    crate::settings::write(&state.inner.settings_path, &settings).expect("write settings");
    assert_eq!(
        get_on(&app, RESULT).await.1["state"],
        "idle",
        "the same diff under another model is not answered from the cache"
    );
}

#[tokio::test]
async fn the_same_diff_in_two_projects_is_two_questions() {
    let inputs = |root: &str| Inputs {
        root: root.into(),
        files: fluid_core::parse_unified_diff(
            "diff --git a/a.rs b/a.rs\n--- a/a.rs\n+++ b/a.rs\n@@ -1 +1,2 @@\n x\n+y\n",
            "",
        ),
        budget: fluid_core::ai_review::AiReviewBudget::default(),
    };
    let (one, two) = (inputs("/work/one"), inputs("/work/two"));
    assert_eq!(one.key("agent"), inputs("/work/one").key("agent"));
    assert_ne!(one.key("agent"), two.key("agent"));
}

#[tokio::test]
async fn cancel_reaches_the_active_projects_run_and_no_other() {
    let agent = Scripted::answering(&good_answer());
    let (_project, state, _app) = app_with(&agent, json!({}));
    let service = &state.inner.ai_review;
    let active = super::inputs::gather(&state).await.expect("inputs").root;
    let other = std::path::PathBuf::from("/some/other/project");

    let (_other_slot, other_token, _) = service.claim(&other).expect("other claim");
    assert!(!service.cancel().await, "the active project has no run");
    assert!(
        !other_token.is_cancelled(),
        "another project's run is left alone"
    );

    let (_slot, token, _) = service.claim(&active).expect("claim");
    assert!(service.cancel().await);
    assert!(token.is_cancelled());
    assert!(!other_token.is_cancelled());
}
