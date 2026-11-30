use super::test_support::*;
use axum::http::{Method, StatusCode};
use fluid_core::{PROJECTS_INDEX_PATH, ProjectIndex, ProjectManifest, ProjectTrust};
use serde_json::{Value, json};
use std::fs;

#[tokio::test]
async fn apply_writes_project_manifest_index_and_activates_it() {
    let sandbox = Sandbox::new();
    let root = checkout(&sandbox.workspace(), ".");
    fs::write(root.join("package.json"), "{}").expect("package.json");
    fs::write(root.join("tsconfig.json"), "{}").expect("tsconfig");
    fs::write(root.join("main.ts"), "export const answer = 42;").expect("source");
    let issues = root.join(".claude/issues");
    fs::create_dir_all(&issues).expect("issues dir");
    fs::write(
        issues.join("1-from-setup.md"),
        "---\nid: 1\ntitle: Issue from setup\nstatus: todo\n---\nBody\n",
    )
    .expect("issue");
    let router = sandbox.router();
    let (status, proposal) = call(
        &router,
        Method::POST,
        "/api/setup/propose",
        guided(&root, &["typescript-static"]),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, result) = call(
        &router,
        Method::POST,
        "/api/setup/apply",
        json!({ "proposal": proposal, "allowPermissions": [] }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(result["projectId"], "atlas");
    assert_eq!(result["active"], true);
    assert_eq!(result["launchPath"], "/");

    let manifest_text =
        fs::read_to_string(root.join(".fluid-coding/project.json")).expect("manifest");
    let manifest: ProjectManifest = serde_json::from_str(&manifest_text).expect("manifest json");
    assert_eq!(manifest.id, "atlas");
    assert_eq!(manifest.repos[0].path.as_deref(), Some("."));
    assert_eq!(manifest.settings.default_trust, ProjectTrust::Propose);
    assert_eq!(manifest.settings.plugins, ["typescript-static"]);
    assert_eq!(manifest.settings.task_providers, ["local"]);

    let index_text = fs::read_to_string(sandbox.home().join(PROJECTS_INDEX_PATH)).expect("index");
    let index: ProjectIndex = serde_json::from_str(&index_text).expect("index json");
    assert_eq!(index.active_id.as_deref(), Some("atlas"));

    let (status, after) = call(&router, Method::GET, "/api/setup/status", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(after["needsSetup"], false);
    assert_eq!(after["projects"][0]["active"], true);
    assert_eq!(after["projects"][0]["id"], "atlas");

    let (status, tasks) = call(&router, Method::GET, "/api/tasks", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(tasks[0]["title"], "Issue from setup");
}

#[tokio::test]
async fn apply_requires_explicit_sensitive_permissions_before_writing() {
    let sandbox = Sandbox::new();
    let root = checkout(&sandbox.workspace(), ".");
    let router = sandbox.router();
    let (status, proposal) = call(
        &router,
        Method::POST,
        "/api/setup/propose",
        guided(&root, &["opencode"]),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, error) = call(
        &router,
        Method::POST,
        "/api/setup/apply",
        json!({ "proposal": proposal, "allowPermissions": [] }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let message = error["error"].as_str().expect("error");
    assert!(message.contains("network:out") && message.contains("process:spawn"));
    assert!(!root.join(".fluid-coding/project.json").exists());
    assert!(!sandbox.home().join(PROJECTS_INDEX_PATH).exists());
    let (status, result) = call(
        &router,
        Method::POST,
        "/api/setup/apply",
        json!({
            "proposal": proposal,
            "allowPermissions": ["network:out", "process:spawn"]
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(result["projectId"], "atlas");
    assert!(root.join(".fluid-coding/project.json").exists());
}
