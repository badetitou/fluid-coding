use super::edit_test_support::{Sandbox, call, proposal, write_project};
use crate::AppState;
use axum::{
    Router,
    http::{Method, StatusCode},
};
use serde_json::json;

#[tokio::test]
async fn rejects_unsafe_paths_task_trust_and_legacy_trust() {
    let workspace = Sandbox::new("reject");
    let state = AppState::try_new_in(workspace.0.clone()).expect("state");
    let router = Router::new().nest("/api", crate::routes::api(state));
    for path in [
        "../escape.txt",
        "/tmp/absolute.txt",
        ".git/hooks/pre-commit",
        ".GIT/config",
        "sub/.git/hooks/post-checkout",
        ".fluid-coding/project.json",
        "sub/.Fluid-Coding/project.json",
        ".fluid/plugins/x/plugin.json",
        ".fluid/plugins.json",
        ".mcp.json",
        ".Claude/Settings.local.json",
    ] {
        let (status, _) = call(
            &router,
            Method::POST,
            "/api/edits/propose",
            proposal(path, "", "b"),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }
    let (status, proposed) = call(
        &router,
        Method::POST,
        "/api/edits/propose",
        proposal("a.txt", "", "b"),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let id = proposed["id"].as_str().expect("id");
    let (status, _) = call(
        &router,
        Method::POST,
        &format!("/api/edits/{id}/apply"),
        json!({ "trust": "task" }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    for legacy in ["propose", "edit"] {
        let (status, body) = call(
            &router,
            Method::POST,
            &format!("/api/edits/{id}/apply"),
            json!({ "trust": legacy }),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let text = body.to_string();
        assert!(text.contains(&format!("`{legacy}`")), "{text}");
        assert!(text.contains("task, ask, auto"), "{text}");
    }
}

#[tokio::test]
async fn rejects_cross_repo_traversal_and_unknown_repos() {
    let workspace = Sandbox::new("cross-repo");
    write_project(
        &workspace.0,
        json!([
            { "key": "web", "path": "apps/web" },
            { "key": "core", "path": "crates/core" }
        ]),
        "web",
    );
    let state = AppState::try_new_in(workspace.0.clone()).expect("state");
    let router = Router::new().nest("/api", crate::routes::api(state));

    for path in ["../core/lib/b.txt", "apps/web/../../outside.txt"] {
        let (status, _) = call(
            &router,
            Method::POST,
            "/api/edits/propose",
            proposal(path, "", "b"),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }
    let mut explicit = proposal("lib/b.txt", "", "b");
    explicit["files"][0]["repo"] = json!("core");
    let (status, _) = call(&router, Method::POST, "/api/edits/propose", explicit).await;
    assert_eq!(status, StatusCode::OK);

    let mut unknown = proposal("a.txt", "", "b");
    unknown["files"][0]["repo"] = json!("missing");
    let (status, _) = call(&router, Method::POST, "/api/edits/propose", unknown).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let mut traversal = proposal("../web/src/a.txt", "", "b");
    traversal["files"][0]["repo"] = json!("core");
    let (status, _) = call(&router, Method::POST, "/api/edits/propose", traversal).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[cfg(unix)]
#[tokio::test]
async fn a_symlink_on_the_path_is_refused_even_when_the_path_looks_harmless() {
    let workspace = Sandbox::new("symlink");
    std::fs::create_dir_all(workspace.0.join(".git/hooks")).expect("hooks");
    std::os::unix::fs::symlink(workspace.0.join(".git/hooks"), workspace.0.join("x"))
        .expect("link");
    let state = AppState::try_new_in(workspace.0.clone()).expect("state");
    let router = Router::new().nest("/api", crate::routes::api(state));
    let (status, body) = call(
        &router,
        Method::POST,
        "/api/edits/propose",
        proposal("x/pre-commit", "", "#!/bin/sh\nid\n"),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert!(body.to_string().contains("symlink"), "{body}");
}
