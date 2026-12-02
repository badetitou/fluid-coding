//! Chats sent "back to Now": a chat the user parks on Home to come back to later. Pure: the server
//! stores the flag on the conversation; this module decides which cards Now shows and what each says.

use serde::{Deserialize, Serialize};

use crate::{ChatSession, RUN_FAILED_PREFIX, TaskChatStatus};

/// Longest summary kept on a card, in characters. The card shows one sentence, not the transcript.
pub const SUMMARY_CHARS: usize = 140;

/// Set on a chat the user sent back to Now. `archived` hides its card without forgetting the chat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackToNow {
    pub parked_at: String,
    #[serde(default)]
    pub archived: bool,
}

/// One card on Now: enough to say where a parked chat stands and to reopen it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NowChatCard {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub status: TaskChatStatus,
    pub task_key: String,
    pub agent: String,
    pub updated_at: String,
    pub parked_at: String,
}

/// `GET /api/chat/back-to-now`, most recently parked first. No card is an empty list, not an error.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NowChatCards {
    #[serde(default)]
    pub cards: Vec<NowChatCard>,
}

/// The one sentence a card shows: the first sentence of the chat's latest message, or of its last
/// prompt while no message has arrived. A failed run says so instead of quoting its error.
pub fn summary(session: &ChatSession) -> String {
    let Some(turn) = session.turns.last() else {
        return String::new();
    };
    let latest = turn
        .messages
        .iter()
        .rev()
        .find(|message| !message.trim().is_empty() && !message.starts_with(RUN_FAILED_PREFIX));
    let text = match latest {
        Some(message) => message.as_str(),
        None if turn
            .messages
            .iter()
            .any(|m| m.starts_with(RUN_FAILED_PREFIX)) =>
        {
            "The last run failed."
        }
        None => turn.prompt.as_str(),
    };
    clip(&first_sentence(text), SUMMARY_CHARS)
}

/// The first line, cut after its first sentence end (`.`, `!`, `?` followed by a space or the end).
fn first_sentence(text: &str) -> String {
    let line = text
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default();
    let chars: Vec<char> = line.chars().collect();
    for (index, window) in chars.windows(2).enumerate() {
        if matches!(window[0], '.' | '!' | '?') && window[1] == ' ' {
            return chars[..=index].iter().collect();
        }
    }
    line.to_string()
}

fn clip(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_string();
    }
    let head: String = text.chars().take(limit.saturating_sub(1)).collect();
    format!("{}…", head.trim_end())
}

/// The chats parked on Now and not archived, most recently parked first.
pub fn now_chat_cards(sessions: &[ChatSession]) -> NowChatCards {
    let mut parked: Vec<(&ChatSession, &BackToNow)> = sessions
        .iter()
        .filter_map(|session| session.back_to_now.as_ref().map(|flag| (session, flag)))
        .filter(|(_, flag)| !flag.archived)
        .collect();
    parked.sort_by(|left, right| right.1.parked_at.cmp(&left.1.parked_at));
    let cards = parked
        .into_iter()
        .map(|(session, flag)| NowChatCard {
            id: session.id.clone(),
            title: session.title.clone(),
            summary: summary(session),
            status: TaskChatStatus::of(session),
            task_key: session.task_key.clone(),
            agent: session.agent.clone(),
            updated_at: session.updated_at.clone(),
            parked_at: flag.parked_at.clone(),
        })
        .collect();
    NowChatCards { cards }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ChatTurn, TrustMode};

    const FIXTURE: &str = include_str!("../../../fixtures/contracts/now-chat-cards.json");

    fn session(id: &str, message: &str, flag: Option<BackToNow>) -> ChatSession {
        ChatSession {
            id: id.into(),
            title: format!("chat {id}"),
            created_at: "2026-11-30T10:00:00Z".into(),
            updated_at: "2026-11-30T10:05:00Z".into(),
            task_key: "local:t1".into(),
            agent: "claude".into(),
            trust: TrustMode::default(),
            back_to_now: flag,
            turns: vec![ChatTurn {
                prompt: "Fix the card layout".into(),
                agent_session: String::new(),
                messages: if message.is_empty() {
                    Vec::new()
                } else {
                    vec![message.into()]
                },
                patches: Vec::new(),
                narrative: None,
                created_at: "2026-11-30T10:00:00Z".into(),
                pending: false,
                tools: Vec::new(),
                attachments: Vec::new(),
                context: None,
            }],
        }
    }

    fn parked(at: &str) -> Option<BackToNow> {
        Some(BackToNow {
            parked_at: at.into(),
            archived: false,
        })
    }

    #[test]
    fn summary_is_the_first_sentence_of_the_latest_message() {
        let text = "I split the card. Then I will run the tests.\nMore detail follows.";
        assert_eq!(summary(&session("a", text, None)), "I split the card.");
        assert_eq!(summary(&session("a", "Done", None)), "Done");
    }

    #[test]
    fn summary_falls_back_to_the_prompt_and_names_a_failed_run() {
        assert_eq!(summary(&session("a", "", None)), "Fix the card layout");
        let failed = format!("{RUN_FAILED_PREFIX}boom");
        assert_eq!(
            summary(&session("a", &failed, None)),
            "The last run failed."
        );
    }

    #[test]
    fn summary_is_clipped_with_an_ellipsis() {
        let long = "word ".repeat(80);
        let text = summary(&session("a", &long, None));
        assert_eq!(text.chars().count(), SUMMARY_CHARS);
        assert!(text.ends_with('…'));
    }

    #[test]
    fn only_parked_unarchived_chats_are_cards_newest_first() {
        let archived = Some(BackToNow {
            parked_at: "2026-11-30T12:00:00Z".into(),
            archived: true,
        });
        let all = [
            session("old", "x", parked("2026-11-30T09:00:00Z")),
            session("hidden", "x", archived),
            session("plain", "x", None),
            session("new", "x", parked("2026-11-30T11:00:00Z")),
        ];
        let ids: Vec<_> = now_chat_cards(&all)
            .cards
            .into_iter()
            .map(|c| c.id)
            .collect();
        assert_eq!(ids, ["new", "old"]);
    }

    #[test]
    fn shared_fixture_matches_the_wire_shape() {
        let parsed: NowChatCards = serde_json::from_str(FIXTURE).expect("fixture");
        let back = serde_json::to_string(&parsed).expect("serialize");
        assert_eq!(
            serde_json::from_str::<NowChatCards>(&back).expect("round trip"),
            parsed
        );
        assert_eq!(parsed.cards.len(), 2);
    }
}
