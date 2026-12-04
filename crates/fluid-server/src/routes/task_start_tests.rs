use std::fs;

use axum::http::{Method, StatusCode};
use serde_json::json;

use crate::{AppState, routes::test_support::write_on};

/// A `kind: pharo` project with a remote URL and no checkout, plus one local task.
fn pharo_workspace() -> std::path::PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let path =
        std::env::temp_dir().join(format!("fluid-pharo-start-{nanos}-{}", std::process::id()));
    fs::create_dir_all(path.join(".fluid-coding")).expect("config dir");
    fs::write(
        path.join(".fluid-coding/project.json"),
        json!({
            "version": 1,
            "id": "pharo-one",
            "name": "Pharo one",
            "kind": "pharo",
            "repos": [{
                "key": "model",
                "remoteUrl": "https://github.com/badetitou/Model.git",
            }],
        })
        .to_string(),
    )
    .expect("manifest");
    path
}

#[tokio::test]
async fn start_work_on_a_pharo_project_creates_no_worktree_and_says_why() {
    let path = pharo_workspace();
    let state = AppState::try_new_in(path.clone()).expect("state");
    // The default agent is checked first; here it is usable, so the Pharo refusal is what answers.
    let settings = crate::settings::GeneralSettings {
        default_agent: Some("opencode".into()),
        ..Default::default()
    };
    crate::settings::write(&state.inner.settings_path, &settings).expect("settings");
    let workspace = state.workspace().await;
    workspace
        .tasks
        .write()
        .await
        .upsert(fluid_core::Task::local(
            1,
            "First task",
            "2026-01-01T00:00:00Z",
        ));
    let app = crate::app(state.clone());
    let (status, body) =
        write_on(&app, Method::POST, "/api/tasks/local%3A1/start", json!({})).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(
        body["error"]
            .as_str()
            .is_some_and(|message| message.contains("Pharo") && message.contains("no worktree")),
        "{body}"
    );
    assert!(
        !path.join(".fluid-coding/worktrees").exists(),
        "a pharo project must not get a task worktree"
    );
    fs::remove_dir_all(path).expect("cleanup");
}
