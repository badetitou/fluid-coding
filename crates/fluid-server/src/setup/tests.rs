use super::test_support::*;
use axum::http::{Method, StatusCode};
use serde_json::{Value, json};
use std::fs;

#[tokio::test]
async fn status_reports_no_project_and_the_real_plugin_registry() {
    let sandbox = Sandbox::new();
    let router = sandbox.router();
    let (status, body) = call(&router, Method::GET, "/api/setup/status", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["needsSetup"], true);
    assert!(
        body["projects"]
            .as_array()
            .is_some_and(|items| items.is_empty())
    );
    let ids = body["availablePlugins"]
        .as_array()
        .expect("plugins")
        .iter()
        .filter_map(|plugin| plugin["id"].as_str())
        .collect::<Vec<_>>();
    assert!(ids.contains(&"fake"));
    assert!(ids.contains(&"structure"));
    assert!(!ids.contains(&"pharo-live"));
    assert_eq!(body["llmAvailable"], false);
    let detected = body["detectedWorkspace"]
        .as_object()
        .expect("detected workspace");
    assert!(!detected["root"].as_str().unwrap_or_default().is_empty());
    assert!(
        detected["repoPaths"]
            .as_array()
            .is_some_and(|paths| !paths.is_empty())
    );
}

#[tokio::test]
async fn chat_cannot_replace_the_detected_local_root() {
    let sandbox = Sandbox::new();
    let checkout_path = checkout(&sandbox.workspace(), ".");
    let root = fs::canonicalize(checkout_path).expect("canonical root");
    let router = sandbox.router();
    let mut request = guided(&root, &[]);
    request["mode"] = json!("chat");
    request["text"] = json!("Refine this project at /definitely/not/a/real/directory");
    let (status, proposal) = call(&router, Method::POST, "/api/setup/propose", request).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        proposal["project"]["root"].as_str(),
        Some(root.to_str().expect("utf8 root"))
    );
    assert!(
        proposal["warnings"]
            .as_array()
            .expect("warnings")
            .iter()
            .any(|warning| warning.to_string().contains("detected local project"))
    );
}

#[tokio::test]
async fn deterministic_proposal_lists_real_checkouts_and_languages() {
    let sandbox = Sandbox::new();
    let root = sandbox.workspace();
    let web = checkout(&root, "apps/web");
    checkout(&root, "crates/core");
    fs::write(web.join("package.json"), "{}").expect("package.json");
    fs::write(web.join("tsconfig.json"), "{}").expect("tsconfig");
    fs::write(web.join("main.ts"), "export const one = 1;").expect("source");
    let router = sandbox.router();
    let (status, proposal) = call(
        &router,
        Method::POST,
        "/api/setup/propose",
        guided(&root, &[]),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(proposal["source"], "deterministic");
    assert_eq!(proposal["project"]["name"], "Atlas");
    let repos = proposal["repos"].as_array().expect("repos");
    let paths = repos
        .iter()
        .map(|repo| repo["path"].as_str().unwrap_or(""))
        .collect::<Vec<_>>();
    assert_eq!(paths, ["apps/web", "crates/core"]);
    assert_eq!(repos[0]["languages"][0], "typescript");
    // No language plugin is proposed: fluid-coding ships no language providers (ADR-0063).
    assert!(proposal["plugins"].as_array().expect("plugins").is_empty());
}

#[tokio::test]
async fn chat_with_missing_directory_asks_a_question_and_never_applies() {
    let sandbox = Sandbox::new();
    let router = sandbox.router();
    let request = json!({
        "mode": "chat",
        "text": "I want to work on project Atlas at /definitely/not/a/real/directory"
    });
    let (status, proposal) = call(&router, Method::POST, "/api/setup/propose", request).await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        !proposal["warnings"]
            .as_array()
            .expect("warnings")
            .is_empty()
    );
    assert!(
        !proposal["questions"]
            .as_array()
            .expect("questions")
            .is_empty()
    );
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
            .is_some_and(|text| text.contains("root"))
    );
    assert!(
        !sandbox
            .workspace()
            .join(".fluid-coding/project.json")
            .exists()
    );
}

#[tokio::test]
async fn hallucinated_plugins_are_dropped_on_propose_and_rejected_on_apply() {
    let sandbox = Sandbox::new();
    let root = checkout(&sandbox.workspace(), ".");
    let router = sandbox.router();
    let (status, proposal) = call(
        &router,
        Method::POST,
        "/api/setup/propose",
        guided(&root, &["imaginary-plugin"]),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        proposal["plugins"]
            .as_array()
            .is_some_and(|items| items.is_empty())
    );
    let warnings = proposal["warnings"].as_array().expect("warnings");
    assert!(
        warnings
            .iter()
            .any(|item| item.to_string().contains("imaginary-plugin"))
    );
    let mut invalid = proposal;
    invalid["plugins"] = json!([{"id": "imaginary-plugin", "enabled": true, "reason": "nope"}]);
    let (status, error) = call(
        &router,
        Method::POST,
        "/api/setup/apply",
        json!({ "proposal": invalid, "allowPermissions": [] }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        error["error"]
            .as_str()
            .is_some_and(|text| text.contains("unknown plugin"))
    );
}
