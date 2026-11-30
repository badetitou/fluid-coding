//! The span fluid records for each background run. Providers export their own spans when they can
//! (Claude, opencode); this one exists for every run, so even a CLI with no telemetry (`ollama run`)
//! shows how long the turn took, which provider ran it, its token usage when known and its failure.

use std::time::{SystemTime, UNIX_EPOCH};

use fluid_core::session_graph::{SpanAttribute, TokenUsage, TraceSpan};

use crate::session_traces::safe_id;

/// `fluid.source` value of a run span; transcript spans use `transcript`.
pub(crate) const RUN_SOURCE: &str = "run";

pub(crate) fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
        })
}

/// The provider a run used. An answer may name an agent mode instead (opencode reports `explore`),
/// so only a known provider id is taken from it; the `fluid` agent ran the selected provider.
pub(crate) fn provider_name(
    plugin: &str,
    reported: Option<&str>,
    selected: Option<&str>,
) -> String {
    let known = |id: &&str| {
        crate::settings::model::PROVIDERS
            .iter()
            .any(|provider| provider.id == *id)
    };
    if let Some(reported) = reported.filter(known) {
        return reported.to_string();
    }
    match plugin {
        crate::agents::FLUID_ID => selected.filter(known).unwrap_or(plugin).to_string(),
        crate::agents::CLAUDE_CODE_ID => "claude".into(),
        _ => plugin.to_string(),
    }
}

/// What one finished run looked like from the server.
pub(crate) struct RunRecord<'a> {
    pub(crate) conversation: &'a str,
    pub(crate) provider: &'a str,
    pub(crate) start_ms: i64,
    pub(crate) end_ms: i64,
    pub(crate) usage: Option<TokenUsage>,
    pub(crate) error: Option<&'a str>,
    /// The team member this run was, for a Start work run by a team (ADR-0050).
    pub(crate) member: Option<MemberTag<'a>>,
}

/// Names the team and member of a run, so the inspector can tell which members ran.
#[derive(Clone, Copy)]
pub(crate) struct MemberTag<'a> {
    pub(crate) team: &'a str,
    pub(crate) member: &'a str,
}

pub(crate) fn run_span(record: &RunRecord<'_>) -> TraceSpan {
    let conversation = safe_id(record.conversation);
    let end_ms = record.end_ms.max(record.start_ms);
    let mut attributes = vec![SpanAttribute {
        key: fluid_core::session_graph::TRANSCRIPT_SOURCE.into(),
        value: RUN_SOURCE.into(),
    }];
    if let Some(tag) = record.member {
        for (key, value) in [
            (fluid_core::TEAM_ID_ATTRIBUTE, tag.team),
            (fluid_core::TEAM_MEMBER_ATTRIBUTE, tag.member),
        ] {
            attributes.push(SpanAttribute {
                key: key.into(),
                value: value.into(),
            });
        }
    }
    if let Some(error) = record.error {
        attributes.push(SpanAttribute {
            key: "error.message".into(),
            value: error.chars().take(256).collect(),
        });
    }
    TraceSpan {
        span_id: format!("{conversation}-run-{}", record.start_ms),
        parent_span_id: None,
        trace_id: conversation.clone(),
        conversation_id: Some(conversation.clone()),
        session_id: Some(conversation),
        operation: "invoke_agent".into(),
        name: match record.member {
            Some(tag) => format!("Run · {} · {}", tag.member, record.provider),
            None => format!("Run · {}", record.provider),
        },
        agent_name: Some(record.provider.to_string()),
        provider_name: Some(record.provider.to_string()),
        start_ms: record.start_ms,
        end_ms,
        duration_ms: u64::try_from(end_ms - record.start_ms).unwrap_or(0),
        tokens: record.usage.clone(),
        error_type: record.error.map(|_| "run_failed".to_string()),
        tool_name: None,
        tool_call_id: None,
        content_ref: None,
        attributes,
    }
}

/// True for a span this module wrote.
pub(crate) fn is_run_span(span: &TraceSpan) -> bool {
    span.attributes.iter().any(|attribute| {
        attribute.key == fluid_core::session_graph::TRANSCRIPT_SOURCE
            && attribute.value == RUN_SOURCE
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_span_is_timed_tagged_and_carries_usage_and_failure() {
        let usage = TokenUsage {
            input: 16,
            output: 960,
            cache_read: 0,
        };
        let span = run_span(&RunRecord {
            conversation: "chat-1",
            provider: "ollama",
            start_ms: 1_000,
            end_ms: 15_000,
            usage: Some(usage.clone()),
            error: Some("exited 1"),
            member: None,
        });
        assert_eq!(span.span_id, "chat-1-run-1000");
        assert_eq!(span.conversation_id.as_deref(), Some("chat-1"));
        assert_eq!(span.duration_ms, 14_000);
        assert_eq!(span.tokens, Some(usage));
        assert_eq!(span.error_type.as_deref(), Some("run_failed"));
        assert_eq!(span.name, "Run · ollama");
        assert!(is_run_span(&span));
    }

    #[test]
    fn the_run_names_the_provider_not_the_agent_mode() {
        assert_eq!(
            provider_name("fluid", Some("explore"), Some("opencode")),
            "opencode"
        );
        assert_eq!(
            provider_name("fluid", Some("claude"), Some("opencode")),
            "claude"
        );
        assert_eq!(provider_name("fluid", None, Some("ollama")), "ollama");
        assert_eq!(provider_name("fluid", None, None), "fluid");
        assert_eq!(provider_name("claude-code", None, None), "claude");
        assert_eq!(provider_name("opencode", Some("build"), None), "opencode");
    }

    #[test]
    fn a_member_run_names_its_team_and_member() {
        let span = run_span(&RunRecord {
            conversation: "chat-1",
            provider: "opencode",
            start_ms: 1,
            end_ms: 2,
            usage: None,
            error: None,
            member: Some(MemberTag {
                team: "core",
                member: "reviewer",
            }),
        });
        assert_eq!(span.name, "Run · reviewer · opencode");
        assert!(is_run_span(&span));
        let has = |key: &str, value: &str| {
            span.attributes
                .iter()
                .any(|attribute| attribute.key == key && attribute.value == value)
        };
        assert!(has(fluid_core::TEAM_ID_ATTRIBUTE, "core"));
        assert!(has(fluid_core::TEAM_MEMBER_ATTRIBUTE, "reviewer"));
    }

    #[test]
    fn a_clock_going_backwards_never_gives_a_negative_duration() {
        let span = run_span(&RunRecord {
            conversation: "chat-1",
            provider: "claude",
            start_ms: 5_000,
            end_ms: 4_000,
            usage: None,
            error: None,
            member: None,
        });
        assert_eq!(span.duration_ms, 0);
        assert_eq!(span.error_type, None);
    }
}
