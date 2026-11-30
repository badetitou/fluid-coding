//! Pure rules of a team run (ADR-0054): who leads, what the lead and a member are told, and which
//! delegations are allowed. Starting sessions and moving bytes live in `fluid-server`.

use crate::teams::{Team, TeamMember};

/// The name of the one MCP tool the lead gets, and of the MCP server that offers it.
pub const DELEGATE_TOOL: &str = "delegate";
pub const MCP_SERVER_NAME: &str = "fluid";

/// Why a `delegate` call is refused. The lead sees the message as the tool's error and the run goes on.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DelegationError {
    #[error("unknown team member `{member}`; the members are: {known}")]
    UnknownMember { member: String, known: String },
    #[error("the task for `{member}` is empty; describe what the member must do")]
    EmptyTask { member: String },
    /// The lead already is that member: a second session with the lead's own role would repeat the
    /// lead, share none of its context, and invite delegation loops. The lead does that work itself.
    #[error("`{member}` is the lead; do that work yourself instead of delegating it")]
    LeadIsMember { member: String },
}

/// The member that leads a run: the team's `lead`, else the first member. `None` for a team with no
/// members, and for a `lead` that names no member (`TeamsDocument::validate` rejects that earlier).
pub fn lead_member(team: &Team) -> Option<&TeamMember> {
    match &team.lead {
        Some(lead) => team.members.iter().find(|member| member.id == *lead),
        None => team.members.first(),
    }
}

/// Checks a `delegate { member, task }` call against the team and returns the member to run.
/// The lead cannot delegate to itself (`DelegationError::LeadIsMember`).
pub fn validate_delegation<'a>(
    team: &'a Team,
    member: &str,
    task: &str,
) -> Result<&'a TeamMember, DelegationError> {
    let member = member.trim();
    let Some(found) = team.members.iter().find(|candidate| candidate.id == member) else {
        let known = team
            .members
            .iter()
            .filter(|candidate| lead_member(team).is_none_or(|lead| lead.id != candidate.id))
            .map(|candidate| candidate.id.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        return Err(DelegationError::UnknownMember {
            member: member.to_string(),
            known,
        });
    };
    if lead_member(team).is_some_and(|lead| lead.id == found.id) {
        return Err(DelegationError::LeadIsMember {
            member: found.id.clone(),
        });
    }
    if task.trim().is_empty() {
        return Err(DelegationError::EmptyTask {
            member: found.id.clone(),
        });
    }
    Ok(found)
}

/// The section added to the lead's prompt: its own role, the roster, and how to delegate.
pub fn lead_prompt_section(team: &Team) -> String {
    let Some(lead) = lead_member(team) else {
        return String::new();
    };
    let mut text = format!(
        "You lead the team `{}` as `{}` ({}).\n",
        team.name, lead.id, lead.role
    );
    if let Some(instructions) = lead
        .instructions
        .as_deref()
        .filter(|i| !i.trim().is_empty())
    {
        text.push_str(&format!("Your instructions: {}\n", instructions.trim()));
    }
    let others: Vec<&TeamMember> = team
        .members
        .iter()
        .filter(|member| member.id != lead.id)
        .collect();
    if others.is_empty() {
        text.push_str("The team has no other member: do the work yourself.\n");
        return text;
    }
    text.push_str("Team members you can delegate to:\n");
    for member in others {
        text.push_str(&format!("- {}: {}\n", member.id, member.role));
    }
    text.push_str(&format!(
        "Delegate work with the `{DELEGATE_TOOL}` tool of the `{MCP_SERVER_NAME}` MCP server: \
         `{DELEGATE_TOOL} {{ member, task }}`. It returns the member's final answer.\n\
         Delegate one task at a time and wait for its answer before the next. Members cannot see \
         this conversation: write each task so it stands alone, with the goal, the files or facts \
         it needs and what to report back. Members work in the same directory as you, with the \
         same access, and cannot delegate in turn. Review each answer before you rely on it, then \
         give the final answer yourself.\n"
    ));
    text
}

/// What a member is asked: its role and instructions first, then the task the lead wrote.
pub fn member_task_prompt(member: &TeamMember, task: &str) -> String {
    let mut text = format!("You are `{}`, the team's {}.\n", member.id, member.role);
    if let Some(instructions) = member
        .instructions
        .as_deref()
        .filter(|instructions| !instructions.trim().is_empty())
    {
        text.push_str(&format!("Instructions: {}\n", instructions.trim()));
    }
    text.push_str(&format!("Task from the team lead:\n{}\n", task.trim()));
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn member(id: &str, role: &str) -> TeamMember {
        TeamMember {
            id: id.into(),
            role: role.into(),
            provider_id: "opencode".into(),
            model: None,
            instructions: None,
        }
    }

    fn team(lead: Option<&str>) -> Team {
        Team {
            id: "core".into(),
            name: "Core".into(),
            members: vec![
                member("planner", "plans the work"),
                member("builder", "implements"),
                member("reviewer", "reviews"),
            ],
            lead: lead.map(str::to_string),
        }
    }

    #[test]
    fn the_lead_is_the_named_member_else_the_first() {
        assert_eq!(
            lead_member(&team(None)).map(|m| m.id.as_str()),
            Some("planner")
        );
        assert_eq!(
            lead_member(&team(Some("reviewer"))).map(|m| m.id.as_str()),
            Some("reviewer")
        );
        assert!(lead_member(&team(Some("ghost"))).is_none());
        let empty = Team {
            members: Vec::new(),
            ..team(None)
        };
        assert!(lead_member(&empty).is_none());
    }

    #[test]
    fn the_roster_lists_the_other_members_and_says_how_to_delegate() {
        let section = lead_prompt_section(&team(Some("reviewer")));
        assert!(section.contains("- planner: plans the work"), "{section}");
        assert!(section.contains("- builder: implements"));
        assert!(
            !section.contains("- reviewer:"),
            "the lead is not on its own roster"
        );
        assert!(section.contains("`delegate` tool"));
        assert!(section.contains("one task at a time"));
        assert!(section.contains("cannot see this conversation"));
    }

    #[test]
    fn a_lone_lead_is_told_to_work_alone() {
        let mut alone = team(None);
        alone.members.truncate(1);
        let section = lead_prompt_section(&alone);
        assert!(section.contains("do the work yourself"));
        assert!(!section.contains("`delegate` tool"));
        assert_eq!(
            lead_prompt_section(&Team {
                members: Vec::new(),
                ..alone
            }),
            ""
        );
    }

    #[test]
    fn a_member_is_told_its_role_and_instructions_before_the_task() {
        let mut builder = member("builder", "implements");
        builder.instructions = Some("  Keep changes small.  ".into());
        let prompt = member_task_prompt(&builder, " Fix the parser ");
        let role = prompt.find("implements").expect("role");
        let instructions = prompt.find("Keep changes small.").expect("instructions");
        let task = prompt.find("Fix the parser").expect("task");
        assert!(role < instructions && instructions < task, "{prompt}");
        assert!(!member_task_prompt(&member("a", "r"), "t").contains("Instructions"));
    }

    #[test]
    fn delegation_is_validated() {
        let team = team(None);
        assert_eq!(
            validate_delegation(&team, "builder", "do it").map(|m| m.id.as_str()),
            Ok("builder")
        );
        assert_eq!(
            validate_delegation(&team, " builder ", "do it").map(|m| m.id.as_str()),
            Ok("builder")
        );
        let unknown = validate_delegation(&team, "ghost", "x").expect_err("unknown");
        assert!(matches!(unknown, DelegationError::UnknownMember { .. }));
        let message = unknown.to_string();
        assert!(message.contains("builder, reviewer") && !message.contains("planner"));
        assert_eq!(
            validate_delegation(&team, "builder", "  "),
            Err(DelegationError::EmptyTask {
                member: "builder".into()
            })
        );
        assert_eq!(
            validate_delegation(&team, "planner", "x"),
            Err(DelegationError::LeadIsMember {
                member: "planner".into()
            })
        );
    }
}
