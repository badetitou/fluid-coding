//! The earlier turns of a conversation, written as text in front of the next message. An agent run
//! starts a fresh session, so without this it would not see what was said before. Pure: no I/O.

use fluid_core::ChatTurn;

/// The finished turns as `User:` / `Assistant:` pairs, oldest first, each message in full, or `None`
/// when there are none. A turn still running is left out: it has no answer yet.
pub(crate) fn render_history(turns: &[ChatTurn]) -> Option<String> {
    let blocks: Vec<String> = turns
        .iter()
        .filter(|turn| !turn.pending)
        .map(|turn| {
            format!(
                "User: {}\nAssistant: {}",
                turn.prompt.trim(),
                turn.messages.join("\n").trim()
            )
        })
        .collect();
    if blocks.is_empty() {
        return None;
    }
    Some(format!(
        "Earlier in this conversation, oldest first:\n{}",
        blocks.join("\n\n")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use fluid_core::ChatTurn;

    fn turn(prompt: &str, answer: &str, pending: bool) -> ChatTurn {
        ChatTurn {
            prompt: prompt.into(),
            agent_session: String::new(),
            messages: vec![answer.into()],
            patches: Vec::new(),
            narrative: None,
            created_at: "2026-12-02T00:00:00Z".into(),
            pending,
            tools: Vec::new(),
            attachments: Vec::new(),
            context: None,
            model: None,
            usage: None,
            started_at: None,
            ended_at: None,
            cost: None,
        }
    }

    #[test]
    fn no_finished_turn_means_no_history() {
        assert_eq!(render_history(&[]), None);
        assert_eq!(render_history(&[turn("a", "b", true)]), None);
    }

    #[test]
    fn turns_are_listed_oldest_first_and_a_running_one_is_left_out() {
        let turns = [
            turn("first question", "first answer", false),
            turn("second question", "second answer", false),
            turn("still running", "", true),
        ];
        let text = render_history(&turns).expect("history");
        let first = text.find("first question").expect("first");
        let second = text.find("second question").expect("second");
        assert!(first < second, "{text}");
        assert!(text.contains("Assistant: second answer"));
        assert!(!text.contains("still running"), "{text}");
    }

    #[test]
    fn every_message_is_kept_in_full() {
        let long = "y".repeat(50_000);
        let text = render_history(&[turn("ask", &long, false)]).expect("history");
        assert!(text.contains(&long));
        assert!(!text.contains('…'));
    }
}
