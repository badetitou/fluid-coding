//! Agent teams: a named group of provider-neutral members, stored per project in `.fluid/teams.json`.
//! This module is pure: reading and writing the file lives in `fluid-index`.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

/// One member of a team. `provider_id` names an agent plugin; `model` and `instructions` are optional.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamMember {
    pub id: String,
    pub role: String,
    pub provider_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instructions: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Team {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub members: Vec<TeamMember>,
    /// Id of the member that leads a team run. Absent: the first member leads (`lead_member`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lead: Option<String>,
}

/// Wire and file shape: `{ "teams": [...] }`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamsDocument {
    #[serde(default)]
    pub teams: Vec<Team>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TeamError {
    #[error("team id must not be empty")]
    EmptyTeamId,
    #[error("duplicate team id `{0}`")]
    DuplicateTeamId(String),
    #[error("team `{0}` needs a name")]
    EmptyName(String),
    #[error("team `{team}` has a member with an empty id")]
    EmptyMemberId { team: String },
    #[error("team `{team}` has duplicate member id `{member}`")]
    DuplicateMemberId { team: String, member: String },
    #[error("member `{member}` of team `{team}` needs a role")]
    EmptyRole { team: String, member: String },
    #[error("lead `{lead}` of team `{team}` is not a member of the team")]
    UnknownLead { team: String, lead: String },
    #[error("unknown provider `{provider}` for member `{member}` of team `{team}`")]
    UnknownProvider {
        team: String,
        member: String,
        provider: String,
    },
}

impl TeamsDocument {
    /// Turns blank optional fields (`model`, `instructions`, `lead`) into `None`, so they are omitted
    /// on write and never reach a provider as an empty argument.
    pub fn normalize(&mut self) {
        for team in &mut self.teams {
            if team
                .lead
                .as_ref()
                .is_some_and(|lead| lead.trim().is_empty())
            {
                team.lead = None;
            }
        }
        for member in self
            .teams
            .iter_mut()
            .flat_map(|team| team.members.iter_mut())
        {
            for field in [&mut member.model, &mut member.instructions] {
                if field.as_ref().is_some_and(|value| value.trim().is_empty()) {
                    *field = None;
                }
            }
        }
    }

    /// Checks every team against the known provider ids (from the agent plugin registry).
    pub fn validate(&self, known_providers: &[String]) -> Result<(), TeamError> {
        let mut team_ids = HashSet::new();
        for team in &self.teams {
            if team.id.trim().is_empty() {
                return Err(TeamError::EmptyTeamId);
            }
            if !team_ids.insert(team.id.as_str()) {
                return Err(TeamError::DuplicateTeamId(team.id.clone()));
            }
            if team.name.trim().is_empty() {
                return Err(TeamError::EmptyName(team.id.clone()));
            }
            let mut member_ids = HashSet::new();
            for member in &team.members {
                let team_id = team.id.clone();
                if member.id.trim().is_empty() {
                    return Err(TeamError::EmptyMemberId { team: team_id });
                }
                if !member_ids.insert(member.id.as_str()) {
                    return Err(TeamError::DuplicateMemberId {
                        team: team_id,
                        member: member.id.clone(),
                    });
                }
                if member.role.trim().is_empty() {
                    return Err(TeamError::EmptyRole {
                        team: team_id,
                        member: member.id.clone(),
                    });
                }
                if !known_providers.contains(&member.provider_id) {
                    return Err(TeamError::UnknownProvider {
                        team: team_id,
                        member: member.id.clone(),
                        provider: member.provider_id.clone(),
                    });
                }
            }
            if let Some(lead) = &team.lead
                && !member_ids.contains(lead.as_str())
            {
                return Err(TeamError::UnknownLead {
                    team: team.id.clone(),
                    lead: lead.clone(),
                });
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_optional_fields_are_normalised_to_none() {
        let mut blank = TeamMember {
            id: "a".into(),
            role: "dev".into(),
            provider_id: "claude-code".into(),
            model: Some("  ".into()),
            instructions: Some(String::new()),
        };
        let mut doc = TeamsDocument {
            teams: vec![Team {
                id: "core".into(),
                name: "Core".into(),
                members: vec![blank.clone()],
                lead: None,
            }],
        };
        doc.normalize();
        blank = doc.teams[0].members[0].clone();
        assert_eq!(blank.model, None);
        assert_eq!(blank.instructions, None);
        let json = serde_json::to_string(&doc).expect("serialize");
        assert!(!json.contains("\"model\""));
    }

    fn providers() -> Vec<String> {
        vec!["claude-code".into(), "opencode".into()]
    }

    fn member(id: &str, provider: &str) -> TeamMember {
        TeamMember {
            id: id.into(),
            role: "reviewer".into(),
            provider_id: provider.into(),
            model: None,
            instructions: None,
        }
    }

    fn doc(members: Vec<TeamMember>) -> TeamsDocument {
        TeamsDocument {
            teams: vec![Team {
                id: "core".into(),
                name: "Core".into(),
                members,
                lead: None,
            }],
        }
    }

    #[test]
    fn round_trips_and_omits_empty_options() {
        let mut full = member("a", "claude-code");
        full.model = Some("opus".into());
        full.instructions = Some("Be terse".into());
        let original = doc(vec![full, member("b", "opencode")]);
        let json = serde_json::to_string(&original).expect("serialize");
        assert!(json.contains("providerId"));
        assert_eq!(json.matches("\"model\"").count(), 1);
        let back: TeamsDocument = serde_json::from_str(&json).expect("parse");
        assert_eq!(back, original);
        assert_eq!(original.validate(&providers()), Ok(()));
    }

    #[test]
    fn shared_fixture_parses_validates_and_round_trips() {
        let fixture = include_str!("../../../fixtures/contracts/teams.json");
        let parsed: TeamsDocument = serde_json::from_str(fixture).expect("fixture");
        assert_eq!(parsed.teams[0].members.len(), 2);
        assert_eq!(parsed.teams[0].lead.as_deref(), Some("reviewer"));
        assert_eq!(parsed.validate(&providers()), Ok(()));
        let value: serde_json::Value = serde_json::from_str(fixture).expect("value");
        assert_eq!(serde_json::to_value(&parsed).expect("to value"), value);
    }

    #[test]
    fn a_lead_must_be_a_member_and_a_blank_lead_is_dropped() {
        let known = providers();
        let mut with_lead = doc(vec![member("a", "opencode"), member("b", "opencode")]);
        with_lead.teams[0].lead = Some("b".into());
        assert_eq!(with_lead.validate(&known), Ok(()));
        let json = serde_json::to_string(&with_lead).expect("serialize");
        assert!(json.contains("\"lead\":\"b\""));
        with_lead.teams[0].lead = Some("ghost".into());
        assert_eq!(
            with_lead.validate(&known),
            Err(TeamError::UnknownLead {
                team: "core".into(),
                lead: "ghost".into()
            })
        );
        with_lead.teams[0].lead = Some("  ".into());
        with_lead.normalize();
        assert_eq!(with_lead.teams[0].lead, None);
        assert!(
            !serde_json::to_string(&with_lead)
                .expect("json")
                .contains("lead")
        );
    }

    #[test]
    fn rejects_invalid_teams() {
        let known = providers();
        let mut nameless = doc(vec![]);
        nameless.teams[0].name = "  ".into();
        assert_eq!(
            nameless.validate(&known),
            Err(TeamError::EmptyName("core".into()))
        );
        let mut roleless = member("a", "opencode");
        roleless.role = String::new();
        assert!(matches!(
            doc(vec![roleless]).validate(&known),
            Err(TeamError::EmptyRole { .. })
        ));
        let dup = doc(vec![member("a", "opencode"), member("a", "opencode")]);
        assert!(matches!(
            dup.validate(&known),
            Err(TeamError::DuplicateMemberId { .. })
        ));
        let unknown = doc(vec![member("a", "gpt-9")]);
        assert!(matches!(
            unknown.validate(&known),
            Err(TeamError::UnknownProvider { provider, .. }) if provider == "gpt-9"
        ));
        let mut twice = doc(vec![]);
        twice.teams.push(twice.teams[0].clone());
        assert_eq!(
            twice.validate(&known),
            Err(TeamError::DuplicateTeamId("core".into()))
        );
    }
}
