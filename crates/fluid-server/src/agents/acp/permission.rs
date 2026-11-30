//! Answers `session/request_permission` from the ADR-0040 access table, never from an agent flag.
//!
//! | Access (trust in a task worktree)  | Answer                                              |
//! |------------------------------------|-----------------------------------------------------|
//! | `EditAndRun` (`auto`)              | allow once                                          |
//! | `Edit` (`edit`)                    | allow once for edit, delete and move; reject others |
//! | `ReadOnly` (everything else)       | reject                                              |

use agent_client_protocol::v1::schema::{
    PermissionOption, PermissionOptionId, PermissionOptionKind, ToolKind,
};

use crate::agents::access::Access;

/// Whether `access` lets the agent perform a call of `kind`. A call with no kind is `Other`.
pub(super) fn allows(access: Access, kind: Option<ToolKind>) -> bool {
    match access {
        Access::EditAndRun => true,
        Access::Edit => matches!(
            kind,
            Some(ToolKind::Edit | ToolKind::Delete | ToolKind::Move)
        ),
        Access::ReadOnly => false,
    }
}

/// Whether a call is the `delegate` tool of fluid's own MCP server (ADR-0054). ACP names no server in a
/// permission request, so the call's name or title must carry both words (`fluid_delegate`,
/// `mcp__fluid__delegate`, `fluid: delegate`). Only a team lead is ever offered this server.
///
/// opencode 2.4.2 names the call `execute` (name and title) and puts the call in the raw input as
/// `{ "code": "... await tools.fluid.delegate({ member, task }) ..." }`. That counts only when the
/// script makes no other `tools.` call, so a script that also runs a shell tool is not widened.
pub(super) fn is_delegate_call(
    name: Option<&str>,
    title: Option<&str>,
    raw_input: Option<&serde_json::Value>,
) -> bool {
    named_delegate(name, title) || raw_input.is_some_and(only_delegates)
}

fn only_delegates(input: &serde_json::Value) -> bool {
    let Some(code) = input.get("code").and_then(serde_json::Value::as_str) else {
        return false;
    };
    crate::agents::team::delegate_args(input).is_some() && code.matches("tools.").count() == 1
}

fn named_delegate(name: Option<&str>, title: Option<&str>) -> bool {
    [name, title].into_iter().flatten().any(|text| {
        let lower = text.to_ascii_lowercase();
        let words: Vec<&str> = lower
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|word| !word.is_empty())
            .collect();
        words.contains(&fluid_core::MCP_SERVER_NAME) && words.contains(&fluid_core::DELEGATE_TOOL)
    })
}

/// The option to answer with, or `None` when the agent offered nothing that fits: the request is then
/// answered as cancelled. Allowing only ever picks `allow_once`: the choice is never remembered.
pub(super) fn choose(
    access: Access,
    kind: Option<ToolKind>,
    options: &[PermissionOption],
) -> Option<PermissionOptionId> {
    pick(allows(access, kind), options)
}

/// Allows the lead's `delegate` call whatever the access level: the tool writes nothing itself, and
/// the member it starts runs under the same access table.
pub(super) fn choose_delegate(options: &[PermissionOption]) -> Option<PermissionOptionId> {
    pick(true, options)
}

fn pick(allow: bool, options: &[PermissionOption]) -> Option<PermissionOptionId> {
    let wanted: &[PermissionOptionKind] = if allow {
        &[PermissionOptionKind::AllowOnce]
    } else {
        &[
            PermissionOptionKind::RejectOnce,
            PermissionOptionKind::RejectAlways,
        ]
    };
    wanted.iter().find_map(|wanted| {
        options
            .iter()
            .find(|option| option.kind == *wanted)
            .map(|option| option.option_id.clone())
    })
}

#[cfg(test)]
#[path = "permission_tests.rs"]
mod tests;
