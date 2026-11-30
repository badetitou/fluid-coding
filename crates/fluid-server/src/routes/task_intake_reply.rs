//! Prompt and reply handling for task intake: the transcript goes into one prompt, and the agent's
//! answer is read back as one JSON object with a reply, an optional draft and optional questions.

use fluid_core::AgentQuestion;
use serde_json::Value;

use super::task_intake::{IntakeMessage, IntakeReply, IntakeRole};
use super::task_intake_set::{IntakeSetItem, normalize_set};

/// Bounds the question card the prompt asks for (#111). A turn has at most two cards, and each card
/// has at most four items so both intake surfaces stay usable in one screen.
const MAX_QUESTIONS: usize = 2;
const MAX_ITEMS: usize = 4;
const MIN_OPTIONS: usize = 2;
const MAX_OPTIONS: usize = 5;

/// Asks for one JSON object, so the reply can be parsed without trusting prose. `current` is the set
/// the user is looking at: the agent edits it and returns the whole result in `set` (#99).
pub(crate) fn build_prompt(messages: &[IntakeMessage], current: &[IntakeSetItem]) -> String {
    let mut intro = String::from(
        "You help the user turn an idea into issues for this repository. \
         Ask at most two short questions per turn about the goal, scope and acceptance criteria. \
         When a question needs a choice, put it in \"questions\" so the user can answer with buttons \
         instead of typing. Once the outcome is clear, propose the issues.\n\
         Reply with ONLY one JSON object, with no text around it, in this shape:\n\
         {\"reply\": \"<what you say to the user>\", \"questions\": null | [{\"id\": \"<unique id>\", \
         \"items\": [{\"key\": \"<unique id>\", \"header\": \"<short label>\", \
         \"question\": \"<one short sentence>\", \"multiple\": false, \"custom\": false, \
         \"options\": [{\"value\": \"<stable id>\", \"label\": \"<short choice>\", \"description\": \"\"}]}]}], \
         \"draft\": null | {\"title\": \"<one-line outcome>\", \
         \"body\": \"<markdown with Context, Acceptance criteria as - [ ] items, and Out of scope>\", \
         \"subtasks\": [\"<small step>\"]}, \"set\": null | [{\"ref\": \"<short unique id, e.g. a>\", \
         \"title\": \"<one-line outcome>\", \"body\": \"<markdown>\", \
         \"parent\": null | \"<ref of a parent issue in the set>\", \"related\": [\"<ref of a linked issue>\"]}]}\n\
         Use \"questions\" for choices: at most two cards per turn, at most four items per card, and \
         2 to 5 options per item. Set \"multiple\" true only when several choices are valid, and \
         \"custom\" true only when a typed answer is allowed too. Keep \"draft\" and \"set\" null \
         while any question is open. Use \"draft\" for one issue and \"set\" when the idea needs \
         several issues: either linked issues without a parent (\"related\"), or child issues whose \
         \"parent\" is another issue you propose. Never fill both. Each reply carries the complete \
         proposal for this round: return the whole set again when you change it.\n\
         Put your whole answer in \"reply\". Never answer with agent, session, patches, messages or \
         narrative fields.\n",
    );
    if !current.is_empty() {
        let json = serde_json::to_string(current).unwrap_or_else(|_| "[]".into());
        intro.push_str(
            "The set the user is reviewing now is below. Edit it: add, change or remove items, and \
             return the whole resulting set in \"set\".\n",
        );
        intro.push_str(&format!("Current set: {json}\n"));
    }
    intro.push_str("\nConversation so far:\n");
    build_prompt_with(&intro, messages)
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

/// Reads the last usable JSON object in the agent output and checks the fields the web client relies
/// on. Output with no usable JSON object is shown as a plain reply with no draft.
pub(crate) fn parse_reply(text: &str) -> Result<IntakeReply, String> {
    let plain = text.trim();
    if plain.is_empty() {
        return Err("the agent reply is empty".into());
    }
    let Some(mut reply) = read_reply(text) else {
        return Ok(IntakeReply {
            reply: plain.to_string(),
            draft: None,
            set: None,
            questions: None,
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
    if let Some(items) = reply.set.as_mut() {
        normalize_set(items)?;
        if items.is_empty() {
            reply.set = None;
        }
    }
    if let Some(mut questions) = reply.questions.take() {
        normalize_questions(&mut questions)?;
        if !questions.is_empty() {
            reply.questions = Some(questions);
        }
    }
    if reply.draft.is_some() && reply.set.is_some() {
        return Err("the agent proposed both a draft and a set".into());
    }
    if reply.questions.is_some() && (reply.draft.is_some() || reply.set.is_some()) {
        return Err("the agent proposed a question and a proposal together".into());
    }
    Ok(reply)
}

/// Trims a contract-based question card and checks the bounds the prompt promises. An empty array
/// means no question. Every item must be answerable from its options or its explicit custom field.
fn normalize_questions(questions: &mut [AgentQuestion]) -> Result<(), String> {
    if questions.len() > MAX_QUESTIONS {
        return Err(format!(
            "the agent asked more than {MAX_QUESTIONS} questions"
        ));
    }
    let mut ids = std::collections::BTreeSet::new();
    for question in questions.iter_mut() {
        question.id = question.id.trim().to_string();
        if question.id.is_empty() || !ids.insert(question.id.clone()) {
            return Err("a question needs a unique, non-blank id".into());
        }
        if question.items.is_empty() || question.items.len() > MAX_ITEMS {
            return Err(format!("a question needs between 1 and {MAX_ITEMS} items"));
        }
        let mut keys = std::collections::BTreeSet::new();
        for item in question.items.iter_mut() {
            item.key = item.key.trim().to_string();
            item.header = item.header.trim().to_string();
            item.question = item.question.trim().to_string();
            if item.key.is_empty() || !keys.insert(item.key.clone()) {
                return Err("a question item needs a unique, non-blank key".into());
            }
            if item.question.is_empty() {
                return Err("a question item needs a question".into());
            }
            if !(MIN_OPTIONS..=MAX_OPTIONS).contains(&item.options.len()) {
                return Err(format!(
                    "a question item needs {MIN_OPTIONS} to {MAX_OPTIONS} options"
                ));
            }
            let mut values = std::collections::BTreeSet::new();
            for option in item.options.iter_mut() {
                option.value = option.value.trim().to_string();
                option.label = option.label.trim().to_string();
                option.description = option.description.trim().to_string();
                if option.value.is_empty()
                    || option.label.is_empty()
                    || !values.insert(option.value.clone())
                {
                    return Err(
                        "a question option needs a unique, non-blank value and label".into(),
                    );
                }
            }
        }
    }
    Ok(())
}

/// The last JSON object in `text` that decodes as an intake reply. Claude often writes a short
/// explanation before the answer, with stray or example braces on the way, so every `{` is tried
/// and `serde_json` finds that candidate's balanced end instead of slicing from the first brace to
/// the last one. Objects that do not carry a reply are skipped.
fn read_reply(text: &str) -> Option<IntakeReply> {
    text.match_indices('{')
        .filter_map(|(start, _)| {
            let value = serde_json::Deserializer::from_str(&text[start..])
                .into_iter::<Value>()
                .next()?
                .ok()?;
            reply_from_value(&value)
        })
        .next_back()
}

/// Reads the intake reply from a JSON object. The model sometimes answers in the agent contract
/// (`agent`, `session`, `patches`, `messages`) instead of the bare reply, so the reply is looked for
/// inside `messages`, either as an object or as a JSON string. When `messages` holds only plain
/// sentences, they are the reply and the draft and set are dropped: the user sees the questions and
/// the next turn carries the proposal. `narrative` is never shown. Each level is shorter than the one
/// before, so the recursion ends.
fn reply_from_value(value: &Value) -> Option<IntakeReply> {
    if let Ok(reply) = serde_json::from_value::<IntakeReply>(value.clone()) {
        return Some(reply);
    }
    let messages = value.get("messages")?.as_array()?;
    messages
        .iter()
        .find_map(|message| match message {
            Value::Object(_) => reply_from_value(message),
            Value::String(inner) => read_reply(inner),
            _ => None,
        })
        .or_else(|| plain_messages(messages))
}

/// The plain-sentence messages of an agent envelope, joined as one reply with no draft or set.
fn plain_messages(messages: &[Value]) -> Option<IntakeReply> {
    let texts: Vec<&str> = messages
        .iter()
        .filter_map(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .collect();
    if texts.is_empty() {
        return None;
    }
    Some(IntakeReply {
        reply: texts.join("\n\n"),
        draft: None,
        set: None,
        questions: None,
    })
}
