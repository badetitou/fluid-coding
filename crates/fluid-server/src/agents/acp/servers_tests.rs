//! The project's MCP servers reach the agent in `session/new` (ADR-0057).

use std::{path::PathBuf, time::Duration};

use fluid_core::TrustMode;
use serde_json::Value;

use super::run;
use super::run_tests::{config, python_available, request, scratch, worktree};
use crate::agents::tool_servers::McpServerSpec;

/// These tests are the proof that servers reach `session/new`; without python3 they fail, not skip.
const NEEDS_PYTHON: &str = "python3 is required: the scripted ACP agent echoes session/new";

#[tokio::test]
async fn a_run_declares_the_project_servers_in_session_new() {
    assert!(python_available(), "{NEEDS_PYTHON}");
    let dir = scratch("servers");
    let mut config = config("mcp", &[], worktree(&dir));
    config.tool_servers = vec![McpServerSpec {
        name: "pharo".into(),
        command: PathBuf::from("/usr/local/bin/npx"),
        args: ["--yes", "@evref-bl/plexus@2.1.0", "mcp", "--project", "."]
            .map(String::from)
            .to_vec(),
        env: vec![("TOKEN".into(), "x".into())],
    }];
    let response = tokio::time::timeout(
        Duration::from_secs(30),
        run(request(TrustMode::Auto, None), config, None),
    )
    .await
    .expect("the run ends")
    .expect("the agent answers");
    let servers: Vec<Value> = serde_json::from_str(&response.messages[0]).expect("servers");
    assert_eq!(servers.len(), 1, "{servers:?}");
    assert_eq!(servers[0]["name"], "pharo");
    assert_eq!(servers[0]["command"], "/usr/local/bin/npx");
    assert_eq!(
        servers[0]["args"],
        serde_json::json!(["--yes", "@evref-bl/plexus@2.1.0", "mcp", "--project", "."])
    );
    assert_eq!(
        servers[0]["env"],
        serde_json::json!([{ "name": "TOKEN", "value": "x" }])
    );
}

#[tokio::test]
async fn a_run_without_project_servers_declares_none() {
    assert!(python_available(), "{NEEDS_PYTHON}");
    let dir = scratch("no-servers");
    let response = tokio::time::timeout(
        Duration::from_secs(30),
        run(
            request(TrustMode::Auto, None),
            config("mcp", &[], worktree(&dir)),
            None,
        ),
    )
    .await
    .expect("the run ends")
    .expect("the agent answers");
    assert_eq!(response.messages, ["[]"]);
}

#[tokio::test]
async fn an_installed_tools_plugin_is_declared_in_session_new() {
    assert!(python_available(), "{NEEDS_PYTHON}");
    let manifest = r#"{"id":"docs","label":"Docs","kind":"tools","version":"1.0.0","runtime":"process",
        "config":{"name":"docs-server","command":"docs-mcp","args":["--stdio"],"env":{"K":"v"}}}"#;
    let (registry, refused) = crate::plugin_registry::build(
        None,
        &[fluid_core::ReviewTabPluginFile {
            path: ".fluid/plugins/docs/plugin.json".into(),
            contents: Ok(manifest.into()),
        }],
    );
    assert!(refused.is_empty(), "{refused:?}");
    let project: fluid_core::Project = serde_json::from_str(
        r#"{"id":"p","name":"P","workspaceRoot":"/w","activeRepo":"a","repos":[{"key":"a","path":"."}]}"#,
    )
    .expect("project");
    let dir = scratch("installed-servers");
    let mut config = config("mcp", &[], worktree(&dir));
    config.tool_servers = crate::agents::tool_servers::resolve(&registry, &project, |program| {
        Some(PathBuf::from(format!("/opt/{program}")))
    })
    .expect("declared");
    let response = tokio::time::timeout(
        Duration::from_secs(30),
        run(request(TrustMode::Auto, None), config, None),
    )
    .await
    .expect("the run ends")
    .expect("the agent answers");
    let servers: Vec<Value> = serde_json::from_str(&response.messages[0]).expect("servers");
    assert_eq!(servers.len(), 1, "{servers:?}");
    assert_eq!(servers[0]["name"], "docs-server");
    assert_eq!(servers[0]["command"], "/opt/docs-mcp");
    assert_eq!(servers[0]["args"], serde_json::json!(["--stdio"]));
    assert_eq!(
        servers[0]["env"],
        serde_json::json!([{ "name": "K", "value": "v" }])
    );
}
