//! Picks the session mode that sends every change through fluid's permission answers (ADR-0040).
//!
//! Some agents start in a mode where they decide permissions themselves: claude-agent-acp 0.113.0
//! starts in `auto` ("Claude handles permission decisions"), so a read-only run could edit files
//! without fluid ever being asked. When the agent advertises a mode that asks before every change,
//! fluid selects it, and its access table then answers each request. Pure: the agent decides which
//! modes exist, and an agent without such a mode keeps its own (opencode has none; its runs stay
//! prompt-confined as before).

use agent_client_protocol::v1::schema::{SessionModeId, SessionModeState};

use crate::agents::access::Access;

/// Mode ids that ask before each change, most preferred first. `default` is Claude's "Manual"
/// ("Always ask before making changes"); `read-only` is offered by agents that name it so, and
/// only for runs that may not write.
fn preferred(access: Access) -> &'static [&'static str] {
    if access == Access::ReadOnly {
        &["read-only", "default"]
    } else {
        &["default"]
    }
}

/// The mode to switch to, or `None` when the session already uses it or offers none of them.
pub(super) fn select(state: Option<&SessionModeState>, access: Access) -> Option<SessionModeId> {
    let state = state?;
    let wanted = preferred(access).iter().find_map(|id| {
        state
            .available_modes
            .iter()
            .find(|mode| &*mode.id.0 == *id)
            .map(|mode| mode.id.clone())
    })?;
    (wanted != state.current_mode_id).then_some(wanted)
}

/// Whether the session sends tool use through fluid's permission answers at this access: it is already
/// in a mode that asks before each change, or advertises one it can be switched to. An agent that
/// offers none (opencode) decides by itself, and fluid's table never sees its requests.
pub(super) fn is_gated(state: Option<&SessionModeState>, access: Access) -> bool {
    let Some(state) = state else { return false };
    preferred(access)
        .iter()
        .any(|id| &*state.current_mode_id.0 == *id)
        || select(Some(state), access).is_some()
}

#[cfg(test)]
mod tests {
    use agent_client_protocol::v1::schema::{SessionMode, SessionModeState};

    use super::{is_gated, select};
    use crate::agents::access::Access;

    fn state(current: &str, ids: &[&str]) -> SessionModeState {
        SessionModeState::new(
            current.to_string(),
            ids.iter()
                .map(|id| SessionMode::new(id.to_string(), id.to_string()))
                .collect(),
        )
    }

    /// The modes claude-agent-acp 0.113.0 advertises on `session/new`, starting in `auto`.
    fn claude() -> SessionModeState {
        state(
            "auto",
            &[
                "default",
                "acceptEdits",
                "plan",
                "auto",
                "bypassPermissions",
            ],
        )
    }

    #[test]
    fn claude_is_switched_out_of_auto_at_every_access_level() {
        for access in [Access::ReadOnly, Access::Edit, Access::EditAndRun] {
            let chosen = select(Some(&claude()), access).expect("a mode is chosen");
            assert_eq!(&*chosen.0, "default", "{access:?}");
        }
    }

    #[test]
    fn a_read_only_mode_wins_for_read_only_runs_only() {
        let modes = state("auto", &["auto", "read-only", "default"]);
        assert_eq!(
            &*select(Some(&modes), Access::ReadOnly).unwrap().0,
            "read-only"
        );
        assert_eq!(&*select(Some(&modes), Access::Edit).unwrap().0, "default");
    }

    #[test]
    fn nothing_is_sent_when_already_there_or_nothing_fits() {
        assert!(select(Some(&state("default", &["default", "auto"])), Access::Edit).is_none());
        assert!(select(Some(&state("build", &["build", "plan"])), Access::ReadOnly).is_none());
        assert!(select(None, Access::ReadOnly).is_none());
    }

    #[test]
    fn only_an_agent_with_a_mode_that_asks_first_can_be_gated() {
        assert!(is_gated(Some(&claude()), Access::ReadOnly));
        assert!(is_gated(
            Some(&state("default", &["default", "auto"])),
            Access::ReadOnly
        ));
        assert!(is_gated(
            Some(&state("read-only", &["read-only", "build"])),
            Access::ReadOnly
        ));
        // opencode: its own modes, none of them asks fluid first.
        assert!(!is_gated(
            Some(&state("build", &["build", "plan"])),
            Access::ReadOnly
        ));
        assert!(!is_gated(None, Access::ReadOnly));
    }
}
