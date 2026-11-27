//! Prompt and reply handling for task intake: the transcript goes into one prompt, and the agent's
//! answer is read back as one JSON object with a reply and an optional draft.

use serde_json::Value;

use super::task_intake::{IntakeMessage, IntakeReply, IntakeRole};

/// Asks for one JSON object, so the reply can be parsed without trusting prose.
pub(crate) fn build_prompt(messages: &[IntakeMessage]) -> String {
    build_prompt_with(
        "You help the user turn an idea into an issue for this repository. \
         Ask at most two short questions per turn about the goal, scope and acceptance criteria. \
         Once the outcome is clear, propose a draft.\n\
         Reply with ONLY one JSON object, with no text around it, in this shape:\n\
         {\"reply\": \"<what you say to the user>\", \"draft\": null | {\"title\": \"<one-line outcome>\", \
         \"body\": \"<markdown with Context, Acceptance criteria as - [ ] items, and Out of scope>\", \
         \"subtasks\": [\"<small step>\"]}}\n\
         Set \"draft\" to null while you still need answers.\n\nConversation so far:\n",
        messages,
    )
}

/// Appends the transcript to `intro`; shared by the intake and the Teams assistant.
pub(crate) fn build_prompt_with(intro: &str, messages: &[IntakeMessage]) -> String {
    let mut prompt = String::from(intro);
    for message in messages {
        let speaker = match message.role {
            IntakeRole::User => "User",
            IntakeRole::Assistant => "Assistant",
        };
        prompt.push_str(speaker);
        prompt.push_str(": ");
        prompt.push_str(message.content.trim());
        prompt.push('\n');
    }
    prompt.push_str("\nWrite your next reply now.");
    prompt
}

/// Reads the first JSON object in the agent output and checks the fields the web client relies on.
/// Output with no usable JSON object is shown as a plain reply with no draft.
pub(crate) fn parse_reply(text: &str) -> Result<IntakeReply, String> {
    let plain = text.trim();
    if plain.is_empty() {
        return Err("the agent reply is empty".into());
    }
    let parsed = read_object(text).and_then(|value| reply_from_value(&value));
    let Some(mut reply) = parsed else {
        return Ok(IntakeReply {
            reply: plain.to_string(),
            draft: None,
        });
    };
    reply.reply = reply.reply.trim().to_string();
    if reply.reply.is_empty() {
        return Err("the agent reply has an empty reply".into());
    }
    if let Some(draft) = reply.draft.as_mut() {
        draft.title = draft.title.trim().to_string();
        if draft.title.is_empty() {
            return Err("the agent draft has a blank title".into());
        }
        draft.subtasks = draft
            .subtasks
            .iter()
            .map(|subtask| subtask.trim().to_string())
            .collect();
        if draft.subtasks.iter().any(String::is_empty) {
            return Err("the agent draft has a blank sub-task".into());
        }
    }
    Ok(reply)
}

/// The first JSON object in `text`, from its first `{` to its last `}`.
fn read_object(text: &str) -> Option<Value> {
    let start = text.find('{')?;
    let end = text.rfind('}').filter(|end| *end >= start)?;
    serde_json::from_str::<Value>(&text[start..=end]).ok()
}

/// Reads the intake reply from a JSON object. The model sometimes answers in the agent contract
/// (`agent`, `session`, `patches`, `messages`) instead of the bare reply, so the reply is looked for
/// inside `messages`, either as an object or as a JSON string. Each level is shorter than the one
/// before, so the recursion ends.
fn reply_from_value(value: &Value) -> Option<IntakeReply> {
    if let Ok(reply) = serde_json::from_value::<IntakeReply>(value.clone()) {
        return Some(reply);
    }
    value
        .get("messages")?
        .as_array()?
        .iter()
        .find_map(|message| match message {
            Value::Object(_) => reply_from_value(message),
            Value::String(inner) => read_object(inner).and_then(|object| reply_from_value(&object)),
            _ => None,
        })
}
