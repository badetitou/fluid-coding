use super::*;
use crate::routes::now::{
    aggregate,
    tests::{fleet_session, inputs, patch, session_with_patch},
};

use fluid_core::ChatRunState as State;
use std::collections::BTreeSet;

#[test]
fn fleet_lists_each_session_with_its_run_state() {
    let sessions = [
        fleet_session("running", true, false),
        fleet_session("asking", true, true),
        fleet_session("idle", false, false),
        session_with_patch(),
    ];
    let patches = [patch("edit-1", "local:12")];
    let mut input = inputs(&[], None, &patches);
    input.sessions = &sessions;
    let fleet = aggregate(input, |_| None).fleet;
    assert_eq!(fleet.count, 4);
    let states: Vec<_> = fleet.items.iter().map(|a| a.run_state).collect();
    assert_eq!(
        states,
        [State::Running, State::Waiting, State::Idle, State::Waiting]
    );
    let asking: Vec<bool> = fleet.items.iter().map(|a| a.question_pending).collect();
    assert_eq!(asking, [false, true, false, false]);
    assert_eq!(fleet.items[3].last_activity_at, "2026-11-25T10:05:00Z");
}

#[test]
fn the_fleet_names_the_model_of_the_last_turn_else_the_provider() {
    let mut named = fleet_session("named", false, false);
    named.turns.last_mut().expect("turn").model = Some("claude-sonnet-5-5".into());
    let mut bare = fleet_session("bare", false, false);
    bare.turns.last_mut().expect("turn").model = None;
    let fleet = super::fleet(&[named, bare.clone()], &[]);
    assert_eq!(fleet.items[0].model, "claude-sonnet-5-5");
    assert_eq!(fleet.items[1].model, bare.agent);
}

#[test]
fn the_fleet_carries_an_additive_cost_for_the_last_settled_turn() {
    let priced =
        fleet_session("priced", false, false).with_costs(&fluid_core::PriceTable::builtin());
    let mut bare = fleet_session("bare", false, false);
    bare.turns.last_mut().expect("turn").cost = None;
    let mut pending = fleet_session("pending", true, false);
    pending.turns.last_mut().expect("turn").cost = None;
    let fleet = super::fleet(&[priced, bare, pending], &[]);
    let cost = fleet.items[0].cost.as_ref().expect("a priced agent");
    assert_eq!(cost.currency, "USD");
    assert!((cost.amount - 0.00894).abs() < 1e-9);
    assert!(fleet.items[1].cost.is_none());
    assert!(fleet.items[2].cost.is_none());
}

#[test]
fn an_applied_patch_stops_the_fleet_entry_waiting() {
    let sessions = [session_with_patch()];
    let patches = [patch("edit-1", "local:12")];
    let applied: BTreeSet<String> = ["edit-1".to_string()].into();
    let mut input = inputs(&[], None, &patches);
    input.sessions = &sessions;
    input.applied = &applied;
    let fleet = aggregate(input, |_| None).fleet;
    assert_eq!(fleet.items[0].run_state, fluid_core::ChatRunState::Idle);
}

/// 50 sessions, a fifth waiting on a pending patch; `--nocapture` prints the cost per call.
#[test]
fn fleet_of_fifty_sessions_reports_the_expected_states() {
    let mut sessions: Vec<ChatSession> = (0..50)
        .map(|n| fleet_session(&format!("s{n}"), n % 3 == 0, n % 6 == 0))
        .collect();
    let mut proposals = Vec::new();
    for (n, session) in sessions.iter_mut().enumerate().filter(|(n, _)| n % 5 == 1) {
        let proposal = patch(&format!("p{n}"), "local:12");
        session.turns.last_mut().expect("turn").patches = vec![proposal.clone()];
        proposals.push(proposal);
    }
    let pending: Vec<&PatchProposal> = proposals.iter().collect();
    let started = std::time::Instant::now();
    let mut fleet = super::fleet(&sessions, &pending);
    for _ in 0..1000 {
        fleet = super::fleet(&sessions, &pending);
    }
    eprintln!("fleet(50): {:?} per call", started.elapsed() / 1001);
    assert_eq!(fleet.count, 50);
    for (n, agent) in fleet.items.iter().enumerate() {
        let expected = match (n % 3 == 0, n % 6 == 0, n % 5 == 1) {
            (true, true, _) | (false, _, true) => State::Waiting,
            (true, false, _) => State::Running,
            _ => State::Idle,
        };
        assert_eq!(agent.run_state, expected, "session s{n}");
    }
}
