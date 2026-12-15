//! CAT's five base kinds and the tool-name rules that choose one.

use super::super::mcp::mcp_server_of;
use super::super::model::{SpanAttribute, TraceSpan};
use super::types::CatKind;

pub(super) const SHELL: i64 = 0;
pub(super) const FILES: i64 = 1;
pub(super) const AGENTS: i64 = 2;
pub(super) const WEB: i64 = 3;
pub(super) const OTHER: i64 = 4;

/// CAT's base kinds, in its own order, with its colour names.
pub(super) fn kinds() -> Vec<CatKind> {
    [
        ("Shell", "k1"),
        ("Files", "k2"),
        ("Agents", "k3"),
        ("Web", "k4"),
        ("Other", "k5"),
    ]
    .into_iter()
    .map(|(n, c)| CatKind {
        n: n.into(),
        c: c.into(),
    })
    .collect()
}

pub(super) fn attribute<'a>(span: &'a TraceSpan, key: &str) -> Option<&'a SpanAttribute> {
    span.attributes
        .iter()
        .find(|attribute| attribute.key == key)
}

/// An MCP call has the `mcp.server` attribute (normalised provider spans) or a name that starts
/// `mcp__`. `tool_type` is a pass-through and is not consulted.
pub(super) fn is_mcp(span: &TraceSpan, tool: &str) -> bool {
    mcp_server_of(span).is_some() || tool.starts_with("mcp__")
}

pub(super) fn kind_of(span: &TraceSpan, tool: &str) -> i64 {
    if is_mcp(span, tool) {
        return OTHER;
    }
    let name: String = tool
        .chars()
        .filter(|c| !matches!(c, '_' | '-' | ' '))
        .map(|c| c.to_ascii_lowercase())
        .collect();
    match name.as_str() {
        "bash" | "bashoutput" | "killshell" | "killbash" | "shell" | "localshell" | "exec"
        | "execcommand" | "commandexecution" | "runshellcommand" | "terminal" | "powershell"
        | "writestdin" | "monitor" => SHELL,
        "read" | "write" | "edit" | "multiedit" | "notebookedit" | "notebookread" | "glob"
        | "grep" | "ls" | "list" | "applypatch" | "patch" | "view" | "create" | "readfile"
        | "writefile" | "editfile" | "findfiles" | "searchfiles" | "listdir" | "codesearch"
        | "viewimage" => FILES,
        "webfetch" | "websearch" | "fetch" | "browse" => WEB,
        "task" | "agent" | "subagent" | "spawnagent" | "workflow" | "sendmessage" | "taskstop"
        | "taskoutput" | "listagents" | "sendinput" | "resumeagent" | "waitagent"
        | "closeagent" => AGENTS,
        _ => OTHER,
    }
}
