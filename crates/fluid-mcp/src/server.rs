//! The MCP server: one tool, `delegate`.

use std::sync::Arc;

use rmcp::{
    ErrorData as McpError, RoleServer, ServerHandler,
    model::{
        CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
        JsonObject, ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig,
        Tool,
    },
    service::RequestContext,
};
use serde_json::{Value, json};

use crate::delegate::DelegateClient;

pub const TOOL_NAME: &str = "delegate";

const DESCRIPTION: &str = "Hand a self-contained task to a named member of your team. \
Give the member everything it needs in `task`, because it does not see this conversation. \
Blocks until the member finishes; the result is the member's final answer.";

/// Name and input schema of the single tool.
pub fn delegate_tool() -> Tool {
    let schema = json!({
        "type": "object",
        "properties": {
            "member": { "type": "string", "minLength": 1, "description": "Name of the team member, as listed in your roster." },
            "task": { "type": "string", "minLength": 1, "description": "A self-contained task for that member." }
        },
        "required": ["member", "task"],
        "additionalProperties": false
    });
    let map: JsonObject = match schema {
        Value::Object(map) => map,
        _ => JsonObject::new(),
    };
    Tool::new(TOOL_NAME, DESCRIPTION, Arc::new(map))
}

/// Validated `delegate` arguments.
#[derive(Debug, PartialEq, Eq)]
pub struct DelegateArgs {
    pub member: String,
    pub task: String,
}

pub fn parse_args(arguments: Option<JsonObject>) -> Result<DelegateArgs, String> {
    let arguments = arguments.ok_or("missing arguments: expected { member, task }")?;
    let field = |name: &str| match arguments.get(name) {
        Some(Value::String(s)) if !s.trim().is_empty() => Ok(s.clone()),
        Some(Value::String(_)) => Err(format!("`{name}` must not be empty")),
        Some(_) => Err(format!("`{name}` must be a string")),
        None => Err(format!("missing required `{name}`")),
    };
    Ok(DelegateArgs {
        member: field("member")?,
        task: field("task")?,
    })
}

#[derive(Clone)]
pub struct DelegateServer {
    client: DelegateClient,
}

impl DelegateServer {
    pub fn new(client: DelegateClient) -> Self {
        Self { client }
    }
}

fn tool_error(text: String) -> CallToolResponse {
    CallToolResult::error(vec![ContentBlock::text(text)]).into()
}

impl ServerHandler for DelegateServer {
    #[allow(deprecated)]
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("fluid", env!("CARGO_PKG_VERSION")))
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, McpError> {
        Ok(ListToolsResult::with_all_items(vec![delegate_tool()]))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, McpError> {
        if request.name.as_ref() != TOOL_NAME {
            return Ok(tool_error(format!("unknown tool `{}`", request.name)));
        }
        let args = match parse_args(request.arguments) {
            Ok(args) => args,
            Err(message) => return Ok(tool_error(format!("invalid_arguments: {message}"))),
        };
        Ok(match self.client.delegate(&args.member, &args.task).await {
            Ok(answer) => CallToolResult::success(vec![ContentBlock::text(answer)]).into(),
            Err(failure) => tool_error(failure.render()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obj(v: Value) -> Option<JsonObject> {
        v.as_object().cloned()
    }

    #[test]
    fn schema_requires_member_and_task() {
        let tool = delegate_tool();
        assert_eq!(tool.name, "delegate");
        let schema = Value::Object((*tool.input_schema).clone());
        assert_eq!(schema["required"], json!(["member", "task"]));
        assert_eq!(schema["properties"]["member"]["type"], "string");
        assert_eq!(schema["properties"]["task"]["minLength"], 1);
        let description = tool.description.unwrap_or_default();
        assert!(description.contains("final answer"));
        assert!(description.contains("self-contained"));
    }

    #[test]
    fn validates_arguments() {
        let ok = parse_args(obj(json!({"member": "a", "task": "b"}))).unwrap();
        assert_eq!(ok.member, "a");
        assert!(parse_args(None).is_err());
        assert!(parse_args(obj(json!({"member": "a"}))).is_err());
        assert!(parse_args(obj(json!({"member": "", "task": "b"}))).is_err());
        assert!(parse_args(obj(json!({"member": "a", "task": "  "}))).is_err());
        assert!(parse_args(obj(json!({"member": 1, "task": "b"}))).is_err());
    }
}
