//! A task run by an agent team (ADR-0050): which team Start work chose, the prompt each member gets,
//! and which members the traces show actually ran. Pure: the server runs the members and records
//! the spans; this module only decides and reads.

use serde::{Deserialize, Serialize};

use crate::session_graph::TraceSpan;
use crate::teams::{Team, TeamMember, TeamsDocument};

/// Span attribute naming the team of a member's run span.
pub const TEAM_ID_ATTRIBUTE: &str = "fluid.team.id";
/// Span attribute naming the member of a member's run span.
pub const TEAM_MEMBER_ATTRIBUTE: &str = "fluid.team.member";
/// Longest previous-member summary passed on to the next member, in characters.
pub const SUMMARY_LIMIT: usize = 4_000;

/// The team a task run uses, copied from `.fluid/teams.json` when the run starts, so later edits of
/// the team never rewrite what a past run was planned with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamRun {
    pub team_id: String,
    pub team_name: String,
    pub members: Vec<TeamMember>,
}

impl TeamRun {
    pub fn from_team(team: &Team) -> Self {
        Self {
            team_id: team.id.clone(),
            team_name: team.name.clone(),
            members: team.members.clone(),
        }
    }
}

/// One member as the inspector shows it: `ran` comes from a traced run span, never from the config.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberUsage {
    pub id: String,
    pub role: String,
    pub provider_id: String,
    pub ran: bool,
    pub failed: bool,
}

/// The team of one inspected session. `traced` is false when no run span was recorded at all (session
/// tracing off), so "not used" is never claimed without evidence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamUsage {
    pub team_id: String,
    pub team_name: String,
    pub traced: bool,
    pub members: Vec<MemberUsage>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TeamChoiceError {
    #[error("unknown team `{0}`")]
    UnknownTeam(String),
    #[error("team `{0}` has no members")]
    NoMembers(String),
}

/// Which team runs a task. `requested`: `None` takes the project's first team with members (or the
/// single Fluid Agent when there is none); `Some("")` asks for the single Fluid Agent; `Some(id)`
/// must name a team with members.
pub fn choose_team(
    teams: &TeamsDocument,
    requested: Option<&str>,
) -> Result<Option<TeamRun>, TeamChoiceError> {
    match requested.map(str::trim) {
        None => Ok(teams
            .teams
            .iter()
            .find(|team| !team.members.is_empty())
            .map(TeamRun::from_team)),
        Some("") => Ok(None),
        Some(id) => {
            let team = teams
                .teams
                .iter()
                .find(|team| team.id == id)
                .ok_or_else(|| TeamChoiceError::UnknownTeam(id.to_string()))?;
            if team.members.is_empty() {
                return Err(TeamChoiceError::NoMembers(id.to_string()));
            }
            Ok(Some(TeamRun::from_team(team)))
        }
    }
}

/// The prompt of member `index`. Members run in the team's order in one worktree: the first is the
/// implementer and gets the handoff; each next one gets the handoff, its role and the previous
/// member's summary. A member's own instructions come last.
pub fn member_prompt(
    handoff: &str,
    team: &TeamRun,
    index: usize,
    previous_summary: Option<&str>,
) -> String {
    let Some(member) = team.members.get(index) else {
        return handoff.to_string();
    };
    let mut prompt = handoff.to_string();
    prompt.push_str(&format!(
        "\n\nYou are `{}` ({}), member {} of {} of the team \"{}\".",
        member.id,
        member.role,
        index + 1,
        team.members.len(),
        team.team_name
    ));
    if index == 0 {
        prompt.push_str(" You implement the task; the next members continue from your work.");
    } else if let Some(previous) = index.checked_sub(1).and_then(|i| team.members.get(i)) {
        let summary = previous_summary.map(str::trim).unwrap_or_default();
        let summary: String = summary.chars().take(SUMMARY_LIMIT).collect();
        prompt.push_str(&format!(
            " The previous member `{}` ({}) already worked in this worktree. Continue from its work \
             as the {}.\n\nSummary from `{}`:\n{}",
            previous.id,
            previous.role,
            member.role,
            previous.id,
            if summary.is_empty() {
                "(no summary)"
            } else {
                &summary
            }
        ));
    }
    if let Some(instructions) = member.instructions.as_deref().map(str::trim) {
        if !instructions.is_empty() {
            prompt.push_str("\n\nInstructions for your role:\n");
            prompt.push_str(instructions);
        }
    }
    prompt
}

fn attribute<'a>(span: &'a TraceSpan, key: &str) -> Option<&'a str> {
    span.attributes
        .iter()
        .find(|attribute| attribute.key == key)
        .map(|attribute| attribute.value.as_str())
}

/// Which members of `team` ran, read from the run spans of one session. A member ran when a span
/// carries its team and member ids; it failed when that span has an error.
pub fn team_usage(team: &TeamRun, run_spans: &[TraceSpan]) -> TeamUsage {
    let members = team
        .members
        .iter()
        .map(|member| {
            let spans: Vec<&TraceSpan> = run_spans
                .iter()
                .filter(|span| {
                    attribute(span, TEAM_ID_ATTRIBUTE) == Some(team.team_id.as_str())
                        && attribute(span, TEAM_MEMBER_ATTRIBUTE) == Some(member.id.as_str())
                })
                .collect();
            MemberUsage {
                id: member.id.clone(),
                role: member.role.clone(),
                provider_id: member.provider_id.clone(),
                ran: !spans.is_empty(),
                failed: spans.iter().any(|span| span.error_type.is_some()),
            }
        })
        .collect();
    TeamUsage {
        team_id: team.team_id.clone(),
        team_name: team.team_name.clone(),
        traced: !run_spans.is_empty(),
        members,
    }
}

#[cfg(test)]
#[path = "team_run_tests.rs"]
mod tests;
