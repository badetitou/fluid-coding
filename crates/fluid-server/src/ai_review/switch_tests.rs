//! A reviewer who switches project while a review runs (#319): the answer belongs to the project the run
//! was started for. Its findings are not grounded against the other project's Model and are not cached
//! under the first project's key.

use std::{fs, sync::Arc, time::Duration};

use fluid_core::{ProjectKind, ProjectSettings, Repo};
use serde_json::json;
use tokio::sync::Notify;

use super::{
    route_tests::{app_with, run},
    test_agent::{Script, Scripted, good_answer},
};
use crate::{projects::CreateProjectRequest, routes::test_support::get_on};

const RESULT: &str = "/api/analysis/ai-review/findings";

#[tokio::test]
async fn an_answer_that_lands_after_a_project_switch_is_neither_grounded_nor_cached() {
    let gate = Arc::new(Notify::new());
    let agent = Scripted::new(Script::Gated(gate.clone(), good_answer()));
    let (_path, state, app) = app_with(&agent, json!({}));
    let first = tokio::spawn({
        let app = app.clone();
        async move { run(&app).await }
    });
    for _ in 0..300 {
        if agent.calls() == 1 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(agent.calls(), 1, "the run reached the agent");

    // The reviewer opens another project while the agent is still reading the first one's diff.
    let other = std::env::temp_dir().join(format!("fluid-switch-other-{}", std::process::id()));
    fs::create_dir_all(&other).expect("other root");
    {
        let mut projects = state.inner.projects.write().await;
        projects
            .upsert(CreateProjectRequest {
                id: "other".into(),
                name: "Other".into(),
                root: other.to_string_lossy().to_string(),
                kind: ProjectKind::Local,
                pharo_config: None,
                repos: vec![Repo {
                    key: "app".into(),
                    path: Some(".".into()),
                    remote_url: None,
                    default_branch: None,
                    languages: Vec::new(),
                    trust: None,
                    trusted: true,
                }],
                settings: ProjectSettings::default(),
                relations: Vec::new(),
                active_repo: None,
            })
            .expect("open the other project");
    }
    assert!(
        !state.inner.ai_review.cancel().await,
        "the other project has no run to stop"
    );
    gate.notify_one();
    let (_, body) = first.await.expect("run");
    assert_eq!(
        body["state"], "ready",
        "the reviewer still gets the answer they asked for"
    );
    assert_ne!(body["data"]["findings"][0]["state"], "grounded");

    // Back on the first project: nothing was cached for it by the run that ended elsewhere.
    state
        .inner
        .projects
        .write()
        .await
        .activate("ai-review-one")
        .expect("back");
    assert_eq!(get_on(&app, RESULT).await.1["state"], "idle");
    let _ = fs::remove_dir_all(other);
}
