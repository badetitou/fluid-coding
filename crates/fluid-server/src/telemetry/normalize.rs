//! Adapts provider-specific spans to the pinned GenAI subset the graph understands (ADR-0027).
//!
//! opencode does not emit GenAI spans: it exports its own Effect spans (`Tool.execute`,
//! `SessionStep.attempt`, plus hundreds of internal ones such as `FileSystem.isFile`). Only the two
//! that mean something to a reader are kept and renamed; the rest never reach the store. MCP tool
//! calls are tagged with their server so the graph can show one node per server.
//!
//! # Mapping (ADR-0085 point 7)
//!
//! | opencode (Effect span)                 | Graph (GenAI convention)                              |
//! |----------------------------------------|-------------------------------------------------------|
//! | `Tool.execute`                         | operation `execute_tool`                              |
//! | `SessionStep.attempt`                  | operation `chat`, named `LLM · <gen_ai.request.model>` (`LLM step` if none) |
//! | tool `<server>_<tool>` (not built-in)  | `mcp.server` / `mcp.tool` attributes                  |
//! | everything else (`FileSystem.*`, `sql.*`, `MCP.tools`, `LLM.stream`…) | dropped            |
//!
//! Attribute names (`gen_ai.*`, `session.id`, token usage) are read by `otlp` as for any provider.
//! Sub-agent nesting is in `opencode.rs`. The same MCP tagging also handles Claude Code's
//! `mcp__<server>__<tool>` names, for any provider. Spans of other providers pass through
//! unchanged. Only the opencode service (`resource.service.name = opencode`) is renamed or dropped.

use fluid_core::session_graph::{SpanAttribute, TraceSpan};

const OPENCODE_SERVICE: &str = "opencode";
/// Attribute keys the graph reads to group MCP calls under a server node.
pub(crate) const MCP_SERVER: &str = "mcp.server";
pub(crate) const MCP_TOOL: &str = "mcp.tool";

/// opencode's own tools. Any other tool name with a `<server>_<tool>` shape is an MCP call.
const OPENCODE_BUILTIN: [&str; 24] = [
    "read",
    "grep",
    "glob",
    "shell",
    "bash",
    "edit",
    "write",
    "patch",
    "apply_patch",
    "list",
    "ls",
    "webfetch",
    "websearch",
    "task",
    "subagent",
    "todowrite",
    "todoread",
    "todo_write",
    "todo_read",
    "skill",
    "question",
    "lsp",
    "codesearch",
    "multiedit",
];

/// Keeps what the graph shows and renames it; `None` drops an internal span. Idempotent, so it runs
/// both when a batch is received and when older stored spans are read.
pub(crate) fn normalize(mut span: TraceSpan) -> Option<TraceSpan> {
    if is_opencode(&span) {
        match span.operation.as_str() {
            "Tool.execute" => span.operation = "execute_tool".into(),
            "SessionStep.attempt" => span.operation = "chat".into(),
            "execute_tool" | "chat" => {}
            _ => return None,
        }
    }
    // Stored steps were renamed to `chat` before they were labelled, so the name is checked alone.
    if span.name == "SessionStep.attempt" {
        span.name = step_label(&span);
    }
    if span.operation == "execute_tool" {
        let opencode = is_opencode(&span);
        tag_mcp(&mut span, opencode);
    }
    Some(span)
}

/// A step is one model call: name it by its model, as Claude's are.
fn step_label(span: &TraceSpan) -> String {
    span.attributes
        .iter()
        .find(|attribute| attribute.key == "gen_ai.request.model")
        .map_or_else(
            || "LLM step".into(),
            |model| format!("LLM · {}", model.value),
        )
}

pub(crate) fn is_opencode(span: &TraceSpan) -> bool {
    span.attributes.iter().any(|attribute| {
        attribute.key == "resource.service.name" && attribute.value == OPENCODE_SERVICE
    })
}

fn tag_mcp(span: &mut TraceSpan, opencode: bool) {
    if span
        .attributes
        .iter()
        .any(|attribute| attribute.key == MCP_SERVER)
    {
        return;
    }
    let Some(name) = span.tool_name.as_deref() else {
        return;
    };
    let Some((server, tool)) = mcp_parts(name, opencode) else {
        return;
    };
    let (server, tool) = (server.to_string(), tool.to_string());
    span.attributes.push(SpanAttribute {
        key: MCP_SERVER.into(),
        value: server,
    });
    span.attributes.push(SpanAttribute {
        key: MCP_TOOL.into(),
        value: tool,
    });
}

/// `mcp__server__tool` is Claude Code's naming; `server_tool` is opencode's.
fn mcp_parts(name: &str, opencode: bool) -> Option<(&str, &str)> {
    if let Some(rest) = name.strip_prefix("mcp__") {
        return rest
            .split_once("__")
            .filter(|(server, tool)| !server.is_empty() && !tool.is_empty());
    }
    if !opencode || OPENCODE_BUILTIN.contains(&name) {
        return None;
    }
    name.split_once('_')
        .filter(|(server, tool)| !server.is_empty() && !tool.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(operation: &str, tool: Option<&str>, service: Option<&str>) -> TraceSpan {
        TraceSpan {
            span_id: "a".into(),
            parent_span_id: None,
            trace_id: "t".into(),
            conversation_id: None,
            session_id: Some("ses_1".into()),
            operation: operation.into(),
            name: operation.into(),
            agent_name: None,
            provider_name: None,
            start_ms: 0,
            end_ms: 1,
            duration_ms: 1,
            tokens: None,
            error_type: None,
            tool_name: tool.map(str::to_string),
            tool_call_id: None,
            content_ref: None,
            attributes: service
                .map(|value| {
                    vec![SpanAttribute {
                        key: "resource.service.name".into(),
                        value: value.into(),
                    }]
                })
                .unwrap_or_default(),
            ..Default::default()
        }
    }

    fn server(span: &TraceSpan) -> Option<&str> {
        span.attributes
            .iter()
            .find(|attribute| attribute.key == MCP_SERVER)
            .map(|attribute| attribute.value.as_str())
    }

    #[test]
    fn opencode_tool_and_step_spans_become_genai_operations() {
        let tool = normalize(span("Tool.execute", Some("read"), Some("opencode"))).expect("tool");
        assert_eq!(tool.operation, "execute_tool");
        assert_eq!(server(&tool), None);
        let step = normalize(span("SessionStep.attempt", None, Some("opencode"))).expect("step");
        assert_eq!(step.operation, "chat");
        assert_eq!(step.name, "LLM step", "named by its model, when it has one");
        let mut stored = span("chat", None, Some("opencode"));
        stored.name = "SessionStep.attempt".into();
        stored.attributes.push(SpanAttribute {
            key: "gen_ai.request.model".into(),
            value: "big-pickle".into(),
        });
        assert_eq!(normalize(stored).expect("stored").name, "LLM · big-pickle");
    }

    #[test]
    fn opencode_internal_spans_are_dropped() {
        for name in [
            "FileSystem.isFile",
            "sql.transaction",
            "MCP.tools",
            "LLM.stream",
        ] {
            assert!(
                normalize(span(name, None, Some("opencode"))).is_none(),
                "{name}"
            );
        }
    }

    #[test]
    fn other_providers_are_untouched() {
        let kept = normalize(span("invoke_agent", None, Some("claude-code"))).expect("kept");
        assert_eq!(kept.operation, "invoke_agent");
        assert!(normalize(span("whatever", None, None)).is_some());
    }

    #[test]
    fn mcp_calls_are_tagged_with_their_server() {
        let opencode = normalize(span(
            "Tool.execute",
            Some("pharo_image_list"),
            Some("opencode"),
        ))
        .expect("mcp");
        assert_eq!(server(&opencode), Some("pharo"));
        let claude = normalize(span(
            "execute_tool",
            Some("mcp__github__create_issue"),
            None,
        ))
        .expect("mcp");
        assert_eq!(server(&claude), Some("github"));
        let builtin = normalize(span("Tool.execute", Some("apply_patch"), Some("opencode")))
            .expect("builtin");
        assert_eq!(server(&builtin), None);
        let plain = normalize(span("execute_tool", Some("foo_bar"), None)).expect("plain");
        assert_eq!(server(&plain), None);
    }

    #[test]
    fn normalizing_twice_changes_nothing() {
        let once = normalize(span(
            "Tool.execute",
            Some("pharo_image_list"),
            Some("opencode"),
        ))
        .expect("once");
        let twice = normalize(once.clone()).expect("twice");
        assert_eq!(once, twice);
    }
}
