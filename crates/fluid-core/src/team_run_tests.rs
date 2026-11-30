use super::*;
use crate::session_graph::SpanAttribute;

fn member(id: &str, role: &str) -> TeamMember {
    TeamMember {
        id: id.into(),
        role: role.into(),
        provider_id: "fake".into(),
        model: None,
        instructions: None,
    }
}

fn teams() -> TeamsDocument {
    TeamsDocument {
        teams: vec![
            Team {
                id: "empty".into(),
                name: "Empty".into(),
                members: vec![],
            },
            Team {
                id: "core".into(),
                name: "Core".into(),
                members: vec![
                    member("builder", "implementer"),
                    member("checker", "reviewer"),
                ],
            },
        ],
    }
}

fn span(team: &str, member: &str, error: bool) -> TraceSpan {
    TraceSpan {
        span_id: format!("s-{member}"),
        parent_span_id: None,
        trace_id: "chat-1".into(),
        conversation_id: Some("chat-1".into()),
        session_id: None,
        operation: "invoke_agent".into(),
        name: "Run".into(),
        agent_name: None,
        provider_name: None,
        start_ms: 0,
        end_ms: 1,
        duration_ms: 1,
        tokens: None,
        error_type: error.then(|| "run_failed".into()),
        tool_name: None,
        tool_call_id: None,
        content_ref: None,
        attributes: vec![
            SpanAttribute {
                key: TEAM_ID_ATTRIBUTE.into(),
                value: team.into(),
            },
            SpanAttribute {
                key: TEAM_MEMBER_ATTRIBUTE.into(),
                value: member.into(),
            },
        ],
    }
}

#[test]
fn the_default_is_the_first_team_with_members() {
    let chosen = choose_team(&teams(), None).expect("choice").expect("team");
    assert_eq!(chosen.team_id, "core");
    assert_eq!(chosen.members.len(), 2);
}

#[test]
fn no_team_keeps_the_single_agent() {
    assert_eq!(choose_team(&TeamsDocument::default(), None), Ok(None));
    assert_eq!(choose_team(&teams(), Some("")), Ok(None));
    assert_eq!(choose_team(&teams(), Some("  ")), Ok(None));
}

#[test]
fn an_explicit_team_must_exist_and_have_members() {
    assert_eq!(
        choose_team(&teams(), Some("core"))
            .expect("choice")
            .map(|team| team.team_id),
        Some("core".into())
    );
    assert_eq!(
        choose_team(&teams(), Some("nope")),
        Err(TeamChoiceError::UnknownTeam("nope".into()))
    );
    assert_eq!(
        choose_team(&teams(), Some("empty")),
        Err(TeamChoiceError::NoMembers("empty".into()))
    );
}

#[test]
fn the_first_member_implements_and_the_next_gets_the_previous_summary() {
    let mut team = choose_team(&teams(), Some("core"))
        .expect("choice")
        .expect("team");
    team.members[1].instructions = Some("Only review.".into());
    let first = member_prompt("BRIEF", &team, 0, None);
    assert!(first.starts_with("BRIEF"));
    assert!(first.contains("member 1 of 2"));
    assert!(first.contains("You implement the task"));
    assert!(!first.contains("Summary from"));

    let second = member_prompt("BRIEF", &team, 1, Some("  Added the route.  "));
    assert!(second.starts_with("BRIEF"));
    assert!(second.contains("member 2 of 2"));
    assert!(second.contains("Summary from `builder`:\nAdded the route."));
    assert!(second.ends_with("Instructions for your role:\nOnly review."));

    let blank = member_prompt("BRIEF", &team, 1, None);
    assert!(blank.contains("(no summary)"));
    assert_eq!(member_prompt("BRIEF", &team, 9, None), "BRIEF");
}

#[test]
fn a_long_summary_is_cut() {
    let team = choose_team(&teams(), None).expect("choice").expect("team");
    let long = "x".repeat(SUMMARY_LIMIT + 50);
    let prompt = member_prompt("BRIEF", &team, 1, Some(&long));
    assert_eq!(prompt.matches('x').count(), SUMMARY_LIMIT);
}

#[test]
fn usage_comes_from_the_traced_spans_only() {
    let team = choose_team(&teams(), None).expect("choice").expect("team");
    let usage = team_usage(
        &team,
        &[
            span("core", "builder", true),
            span("other", "checker", false),
        ],
    );
    assert!(usage.traced);
    assert_eq!(usage.team_name, "Core");
    assert!(usage.members[0].ran && usage.members[0].failed);
    assert!(
        !usage.members[1].ran,
        "a span of another team is not this member"
    );

    let both = team_usage(
        &team,
        &[
            span("core", "builder", false),
            span("core", "checker", false),
        ],
    );
    assert!(
        both.members
            .iter()
            .all(|member| member.ran && !member.failed)
    );

    let untraced = team_usage(&team, &[]);
    assert!(!untraced.traced);
    assert!(untraced.members.iter().all(|member| !member.ran));
}
