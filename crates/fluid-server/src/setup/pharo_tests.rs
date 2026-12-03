use super::test_support::*;
use axum::http::{Method, StatusCode};
use fluid_core::{PROJECTS_INDEX_PATH, ProjectIndex};
use serde_json::{Value, json};
use std::{fs, path::Path};

#[tokio::test]
async fn a_chat_url_proposes_a_remote_pharo_project_without_a_local_scan() {
    let sandbox = Sandbox::new();
    let router = sandbox.router();
    let (status, proposal) = call(
        &router,
        Method::POST,
        "/api/setup/propose",
        pharo_chat(PHARO_REMOTE),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(proposal["kind"], "pharo");
    assert_eq!(proposal["taskProvider"], "github");
    assert_eq!(
        proposal["project"]["root"],
        "~/.fluid-coding/projects/model"
    );
    assert!(proposal["repos"][0]["path"].is_null());
    assert_eq!(proposal["repos"][0]["remoteUrl"], PHARO_REMOTE);
    assert_eq!(proposal["repos"][0]["languages"], json!(["pharo"]));
    assert_eq!(proposal["plugins"], json!([]));
    assert!(no_permissions(&proposal));
    assert_eq!(proposal["pharoConfig"]["mode"], "plexus");
    assert_eq!(proposal["pharoConfig"]["command"][2], "@evref-bl/plexus");
    assert!(find_tonel_files(&sandbox.workspace()).is_empty());
}

#[tokio::test]
async fn a_guided_remote_url_is_accepted_with_kind_pharo() {
    let sandbox = Sandbox::new();
    let router = sandbox.router();
    let request = json!({
        "mode": "guided",
        "guided": {
            "name": "Model image",
            "root": "~/.fluid-coding/projects/model",
            "kind": "pharo",
            "pharoConfig": {
                "mode": "plexus",
                "command": ["npx", "--yes", "@evref-bl/plexus", "mcp", "--project", "."],
                "project": "."
            },
            "repos": [{ "repoKey": "model", "remoteUrl": PHARO_REMOTE }],
            "languages": ["pharo"],
            "plugins": [],
            "trust": "task",
            "taskProvider": "local"
        }
    });
    let (status, proposal) = call(&router, Method::POST, "/api/setup/propose", request).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(proposal["kind"], "pharo");
    assert_eq!(proposal["project"]["name"], "Model image");
    assert_eq!(proposal["taskProvider"], "github");
    assert_eq!(proposal["repos"][0]["remoteUrl"], PHARO_REMOTE);
    assert!(proposal["repos"][0]["path"].is_null());
    assert!(no_permissions(&proposal));
    assert!(find_tonel_files(&sandbox.workspace()).is_empty());
}

/// A proposal with no permissions may omit the field or send an empty list.
fn no_permissions(proposal: &Value) -> bool {
    proposal["permissions"]
        .as_array()
        .is_none_or(|permissions| permissions.is_empty())
}

#[tokio::test]
async fn apply_creates_only_metadata_and_activates_the_remote_project() {
    let sandbox = Sandbox::new();
    let router = sandbox.router();
    let (status, proposal) = call(
        &router,
        Method::POST,
        "/api/setup/propose",
        pharo_chat(PHARO_REMOTE),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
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
    assert_eq!(status, StatusCode::OK, "apply result: {result}");
    assert_eq!(result["projectId"], "model");
    assert_eq!(result["active"], true);

    let root = sandbox.home().join(".fluid-coding/projects/model");
    let expected_root = fs::canonicalize(&root).expect("canonical metadata root");
    let manifest: Value = serde_json::from_str(
        &fs::read_to_string(root.join(".fluid-coding/project.json")).expect("manifest"),
    )
    .expect("manifest json");
    assert_eq!(manifest["kind"], "pharo");
    assert_eq!(manifest["pharoConfig"]["mode"], "plexus");
    assert_eq!(manifest["repos"][0]["remoteUrl"], PHARO_REMOTE);
    assert!(manifest["repos"][0]["path"].is_null());
    assert_eq!(manifest["settings"]["taskProviders"], json!(["github"]));
    assert_eq!(manifest["settings"]["plugins"], json!([]));
    assert!(find_tonel_files(&root).is_empty());
    assert!(find_tonel_files(&sandbox.workspace()).is_empty());

    let index_text = fs::read_to_string(sandbox.home().join(PROJECTS_INDEX_PATH)).expect("index");
    let index: ProjectIndex = serde_json::from_str(&index_text).expect("index json");
    assert_eq!(index.active_id.as_deref(), Some("model"));
    let entry = index
        .projects
        .iter()
        .find(|project| project.id == "model")
        .expect("model index entry");
    assert_eq!(entry.root, expected_root.to_string_lossy());
}

#[tokio::test]
async fn invalid_remote_url_is_typed_and_leaves_the_index_unchanged() {
    let sandbox = Sandbox::new();
    let router = sandbox.router();
    let (status, error) = call(
        &router,
        Method::POST,
        "/api/setup/propose",
        pharo_chat("https://github.com/only-owner"),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        error["error"]
            .as_str()
            .is_some_and(|text| text.contains("invalid repo URL"))
    );
    assert!(!sandbox.home().join(PROJECTS_INDEX_PATH).exists());
}

#[tokio::test]
async fn missing_pharo_tools_are_typed_and_leave_the_index_unchanged() {
    let sandbox = Sandbox::new();
    let router = sandbox.router();
    let (status, proposal) = call(
        &router,
        Method::POST,
        "/api/setup/propose",
        pharo_chat(PHARO_REMOTE),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    sandbox.without_pharo_tools();
    let (status, error) = call(
        &router,
        Method::POST,
        "/api/setup/apply",
        json!({
            "proposal": proposal,
            "allowPermissions": ["network:out", "process:spawn"]
        }),
    )
    .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert!(
        error["error"]
            .as_str()
            .is_some_and(|text| text.contains("node"))
    );
    assert!(!sandbox.home().join(PROJECTS_INDEX_PATH).exists());
}

#[tokio::test]
async fn refused_permissions_do_not_create_a_metadata_root_or_index_entry() {
    let sandbox = Sandbox::new();
    let router = sandbox.router();
    let mut request = pharo_chat(PHARO_REMOTE);
    request["guided"] = json!({ "kind": "pharo", "plugins": ["opencode"] });
    let (status, proposal) = call(&router, Method::POST, "/api/setup/propose", request).await;
    assert_eq!(status, StatusCode::OK, "proposal: {proposal}");
    let (status, error) = call(
        &router,
        Method::POST,
        "/api/setup/apply",
        json!({ "proposal": proposal, "allowPermissions": [] }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        error["error"]
            .as_str()
            .is_some_and(|text| text.contains("network:out") && text.contains("process:spawn"))
    );
    assert!(!sandbox.home().join(".fluid-coding/projects/model").exists());
    assert!(!sandbox.home().join(PROJECTS_INDEX_PATH).exists());
}

fn find_tonel_files(root: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let Ok(entries) = fs::read_dir(root) else {
        return found;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(find_tonel_files(&path));
        } else if path
            .extension()
            .is_some_and(|extension| extension == "tonel")
        {
            found.push(path.to_string_lossy().to_string());
        }
    }
    found
}
