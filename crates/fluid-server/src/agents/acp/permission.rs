//! Answers `session/request_permission` from the ADR-0040 access table, never from an agent flag.
//!
//! | Access (trust in a task worktree)  | Answer                                              |
//! |------------------------------------|-----------------------------------------------------|
//! | `EditAndRun` (`auto`)              | allow once                                          |
//! | `Edit` (`ask`)                     | allow once for edit, delete and move; reject others |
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

/// The option to answer with, or `None` when the agent offered nothing that fits: the request is then
/// answered as cancelled. Allowing only ever picks `allow_once`: the choice is never remembered.
pub(super) fn choose(
    access: Access,
    kind: Option<ToolKind>,
    options: &[PermissionOption],
) -> Option<PermissionOptionId> {
    pick(allows(access, kind), options)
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
