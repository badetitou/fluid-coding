use std::path::PathBuf;

use agent_client_protocol::v1::schema::PermissionOptionKind;
use fluid_core::TrustMode;

use super::*;
use crate::agents::access::Workdir;

fn options() -> Vec<PermissionOption> {
    vec![
        PermissionOption::new("always", "Always", PermissionOptionKind::AllowAlways),
        PermissionOption::new("once", "Once", PermissionOptionKind::AllowOnce),
        PermissionOption::new("no", "No", PermissionOptionKind::RejectOnce),
    ]
}

const KINDS: [Option<ToolKind>; 10] = [
    Some(ToolKind::Read),
    Some(ToolKind::Edit),
    Some(ToolKind::Delete),
    Some(ToolKind::Move),
    Some(ToolKind::Search),
    Some(ToolKind::Execute),
    Some(ToolKind::Think),
    Some(ToolKind::Fetch),
    Some(ToolKind::Other),
    None,
];

fn id(option: Option<PermissionOptionId>) -> Option<String> {
    option.map(|id| id.to_string())
}

#[test]
fn auto_in_a_worktree_allows_every_kind_once() {
    for kind in KINDS {
        assert_eq!(
            id(choose(Access::EditAndRun, kind, &options())).as_deref(),
            Some("once"),
            "{kind:?}"
        );
    }
}

#[test]
fn edit_in_a_worktree_allows_only_file_changes() {
    for kind in KINDS {
        let changes = matches!(
            kind,
            Some(ToolKind::Edit | ToolKind::Delete | ToolKind::Move)
        );
        let expected = if changes { "once" } else { "no" };
        assert_eq!(
            id(choose(Access::Edit, kind, &options())).as_deref(),
            Some(expected),
            "{kind:?}"
        );
    }
}

#[test]
fn read_only_rejects_every_kind() {
    for kind in KINDS {
        assert_eq!(
            id(choose(Access::ReadOnly, kind, &options())).as_deref(),
            Some("no"),
            "{kind:?}"
        );
    }
}

#[test]
fn the_table_follows_trust_and_workdir_not_a_flag() {
    let tree = Workdir::TaskWorktree(PathBuf::from("/w"));
    let project = Workdir::Project(PathBuf::from("/p"));
    let access = |trust, dir: Option<&Workdir>| Access::resolve(trust, dir);
    assert!(allows(
        access(TrustMode::Auto, Some(&tree)),
        Some(ToolKind::Execute)
    ));
    assert!(!allows(
        access(TrustMode::Edit, Some(&tree)),
        Some(ToolKind::Execute)
    ));
    assert!(allows(
        access(TrustMode::Edit, Some(&tree)),
        Some(ToolKind::Edit)
    ));
    assert!(!allows(
        access(TrustMode::Propose, Some(&tree)),
        Some(ToolKind::Edit)
    ));
    for trust in [TrustMode::Propose, TrustMode::Edit, TrustMode::Auto] {
        assert!(!allows(access(trust, Some(&project)), Some(ToolKind::Edit)));
        assert!(!allows(access(trust, None), Some(ToolKind::Edit)));
    }
}

#[test]
fn allow_never_picks_a_remembered_choice() {
    let only_always = vec![PermissionOption::new(
        "always",
        "Always",
        PermissionOptionKind::AllowAlways,
    )];
    assert_eq!(
        choose(Access::EditAndRun, Some(ToolKind::Edit), &only_always),
        None
    );
}

#[test]
fn reject_falls_back_to_reject_always_then_to_cancel() {
    let always = vec![PermissionOption::new(
        "never",
        "Never",
        PermissionOptionKind::RejectAlways,
    )];
    assert_eq!(
        id(choose(Access::ReadOnly, None, &always)).as_deref(),
        Some("never")
    );
    assert_eq!(choose(Access::ReadOnly, None, &[]), None);
}

#[test]
fn only_the_fluid_servers_delegate_tool_is_a_delegate_call() {
    for (name, title) in [
        (Some("delegate"), Some("fluid: delegate")),
        (None, Some("fluid_delegate")),
        (Some("mcp__fluid__delegate"), None),
        (Some("Fluid-Delegate"), Some("whatever")),
    ] {
        assert!(is_delegate_call(name, title, None), "{name:?} {title:?}");
    }
    for (name, title) in [
        (None, None),
        (Some("delegate"), Some("other: delegate")),
        (Some("fluid_read"), Some("fluid: read file")),
        (Some("fluidx_delegatey"), None),
        (Some("shell"), Some("Run delegate.sh")),
    ] {
        assert!(!is_delegate_call(name, title, None), "{name:?} {title:?}");
    }
}

#[test]
fn a_delegate_call_is_allowed_once_whatever_the_access_level() {
    assert_eq!(id(choose_delegate(&options())).as_deref(), Some("once"));
    // Nothing else is widened: a read-only run still rejects an `other` call.
    assert_eq!(
        id(choose(Access::ReadOnly, Some(ToolKind::Other), &options())).as_deref(),
        Some("no")
    );
}

/// The real request (opencode 2.4.2, `fixtures/acp/opencode-2.4.2-mcp-permission.json`): name and
/// title are both `execute`, the delegate call is only in the raw input.
#[test]
fn opencodes_execute_wrapper_is_a_delegate_call_only_when_it_does_nothing_else() {
    let request: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/acp/opencode-2.4.2-mcp-permission.json"
    ))
    .expect("recorded request");
    let call = &request["params"]["toolCall"];
    let (name, title) = (call["name"].as_str(), call["title"].as_str());
    assert_eq!((name, title), (Some("execute"), Some("execute")));
    assert!(!is_delegate_call(name, title, None));
    assert!(is_delegate_call(name, title, Some(&call["rawInput"])));
    let sneaky = serde_json::json!({ "code": "await tools.bash({ command: \"rm -rf x\" });\nawait tools.fluid.delegate({ member: \"a\", task: \"b\" });" });
    assert!(!is_delegate_call(name, title, Some(&sneaky)));
    let shell = serde_json::json!({ "command": "ls" });
    assert!(!is_delegate_call(Some("shell"), Some("ls"), Some(&shell)));
}

/// The real request (claude-agent-acp 0.113.0, `fixtures/acp/claude-agent-acp-0.113.0-mcp-permission.json`,
/// asked in the `default` mode; the adapter's `auto` mode never asks): the name is
/// `mcp__fluid__delegate`, the title `fluid: delegate`, and the offered options include an
/// `allow_always` that must never be chosen.
#[test]
fn claudes_delegate_request_is_allowed_once_and_other_mcp_tools_are_not() {
    let request: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/acp/claude-agent-acp-0.113.0-mcp-permission.json"
    ))
    .expect("recorded request");
    let call = &request["params"]["toolCall"];
    let (name, title) = (call["name"].as_str(), call["title"].as_str());
    assert_eq!(
        (name, title),
        (Some("mcp__fluid__delegate"), Some("fluid: delegate"))
    );
    assert!(is_delegate_call(name, title, Some(&call["rawInput"])));
    let options: Vec<PermissionOption> =
        serde_json::from_value(request["params"]["options"].clone()).expect("options");
    assert_eq!(
        choose_delegate(&options).map(|id| id.to_string()),
        Some("allow-once".to_string())
    );
    // Another server's delegate, and another tool of ours, stay out.
    assert!(!is_delegate_call(
        Some("mcp__other__delegate"),
        Some("other: delegate"),
        None
    ));
    assert!(!is_delegate_call(
        Some("mcp__fluid__other"),
        Some("fluid: other"),
        None
    ));
}
