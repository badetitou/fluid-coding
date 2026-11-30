//! End to end over the MCP protocol: rmcp client <-> the bridge server <-> mock HTTP.

mod common;

use common::{dead_url, spawn_mock};
use fluid_mcp::{BridgeConfig, DelegateClient, DelegateServer};
use rmcp::{
    ServiceExt,
    model::{CallToolRequestParams, CallToolResult, ContentBlock},
};
use serde_json::json;

async fn connect(server_url: &str) -> rmcp::service::RunningService<rmcp::RoleClient, ()> {
    let config = BridgeConfig::parse(["--server", server_url, "--run", "r"], Some("t".into()))
        .expect("config");
    let service = DelegateServer::new(DelegateClient::new(&config).expect("client"));
    let (server_io, client_io) = tokio::io::duplex(8192);
    tokio::spawn(async move {
        if let Ok(running) = service.serve(server_io).await {
            let _ = running.waiting().await;
        }
    });
    ().serve(client_io).await.expect("initialize")
}

fn text(result: &CallToolResult) -> String {
    match result.content.first() {
        Some(ContentBlock::Text(t)) => t.text.clone(),
        other => panic!("expected text, got {other:?}"),
    }
}

fn args(member: &str, task: &str) -> CallToolRequestParams {
    CallToolRequestParams::new("delegate").with_arguments(
        json!({"member": member, "task": task})
            .as_object()
            .cloned()
            .expect("object"),
    )
}

#[tokio::test]
async fn lists_exactly_the_delegate_tool() {
    let client = connect(&dead_url().await).await;
    let tools = client.list_all_tools().await.expect("tools");
    assert_eq!(tools.len(), 1);
    assert_eq!(tools[0].name, "delegate");
    assert_eq!(tools[0].input_schema["required"], json!(["member", "task"]));
}

#[tokio::test]
async fn call_returns_the_answer_as_text() {
    let mock = spawn_mock(200, r#"{"answer":"all green"}"#).await;
    let client = connect(&mock.url).await;
    let result = client
        .call_tool(args("qa", "run tests"))
        .await
        .expect("call");
    assert_eq!(result.is_error, Some(false));
    assert_eq!(text(&result), "all green");
}

#[tokio::test]
async fn call_maps_typed_errors_and_refused_connections_to_tool_errors() {
    let mock = spawn_mock(
        409,
        r#"{"error":{"code":"busy","message":"a child is running"}}"#,
    )
    .await;
    let client = connect(&mock.url).await;
    let result = client.call_tool(args("qa", "t")).await.expect("call");
    assert_eq!(result.is_error, Some(true));
    assert_eq!(text(&result), "busy: a child is running");

    let client = connect(&dead_url().await).await;
    let result = client.call_tool(args("qa", "t")).await.expect("call");
    assert_eq!(result.is_error, Some(true));
    assert!(text(&result).contains("fluid-coding is not running"));
}

#[tokio::test]
async fn invalid_arguments_never_reach_the_server() {
    let mock = spawn_mock(200, r#"{"answer":"x"}"#).await;
    let client = connect(&mock.url).await;
    let result = client.call_tool(args("", "t")).await.expect("call");
    assert_eq!(result.is_error, Some(true));
    assert!(mock.seen.lock().expect("lock").is_empty());
}
