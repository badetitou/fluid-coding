use super::*;

fn user(content: &str) -> IntakeMessage {
    IntakeMessage {
        role: IntakeRole::User,
        content: content.into(),
    }
}

fn assistant(content: &str) -> IntakeMessage {
    IntakeMessage {
        role: IntakeRole::Assistant,
        content: content.into(),
    }
}

#[test]
fn accepts_a_question_turn_without_a_draft() {
    let reply =
        parse_reply(r#"{"reply": "Which screen is affected?", "draft": null}"#).expect("question");
    assert_eq!(reply.reply, "Which screen is affected?");
    assert!(reply.draft.is_none());
    assert!(reply.questions.is_empty());
}

#[test]
fn reads_questions_from_the_reply_json() {
    let text = r#"{"reply": "Two details first.", "draft": null, "set": null, "questions": [
        {"id": "scope", "items": [{"key": "screen", "header": "Screen",
        "question": "Where?", "options": [{"value": "board", "label": "Board", "description": ""}],
        "multiple": false, "custom": false}]}]}"#;
    let reply = parse_reply(text).expect("questions");
    assert!(reply.draft.is_none() && reply.set.is_none());
    let question = reply.questions.first().expect("question");
    assert_eq!(question.id, "scope");
    assert_eq!(question.items[0].key, "screen");
    assert_eq!(question.items[0].options[0].label, "Board");
}

#[test]
fn reads_a_draft_wrapped_in_prose() {
    let text = "Here it is:\n{\"reply\": \"Draft ready.\", \"draft\": {\"title\": \" Export CSV \", \
                \"body\": \"## Context\", \"subtasks\": [\"Add button\", \" Test export \"]}}\nThanks";
    let reply = parse_reply(text).expect("draft");
    let draft = reply.draft.expect("draft present");
    assert_eq!(draft.title, "Export CSV");
    assert_eq!(draft.subtasks, vec!["Add button", "Test export"]);
}

#[test]
fn shows_output_without_a_json_object_as_a_plain_reply() {
    let reply = parse_reply("  I cannot help with that.\n").expect("plain");
    assert_eq!(reply.reply, "I cannot help with that.");
    assert!(reply.draft.is_none());
    assert_eq!(
        parse_reply("} before {").expect("plain").reply,
        "} before {"
    );
    assert_eq!(
        parse_reply("Try {this} one").expect("plain").reply,
        "Try {this} one"
    );
    assert!(parse_reply("  \n").is_err());
}

#[test]
fn reads_a_fenced_json_reply() {
    let text = "```json\n{\"reply\": \"Draft ready.\", \"draft\": {\"title\": \"Export\"}}\n```";
    let reply = parse_reply(text).expect("fenced");
    assert_eq!(reply.draft.expect("draft").title, "Export");
}

#[test]
fn reads_a_draft_after_braces_in_the_prose() {
    let text = "I kept {title} and {body} short, then wrote:\n\
                {\"reply\": \"Draft ready.\", \"draft\": {\"title\": \"Export CSV\", \
                \"body\": \"## Context\", \"subtasks\": [\"Add button\"]}}";
    let reply = parse_reply(text).expect("braced prose");
    assert_eq!(reply.reply, "Draft ready.");
    let draft = reply.draft.expect("draft");
    assert_eq!(draft.title, "Export CSV");
    assert_eq!(draft.subtasks, vec!["Add button"]);
}

#[test]
fn reads_a_draft_after_an_unbalanced_brace_in_the_prose() {
    let text = "The shape is { roughly -\n\
                {\"reply\": \"Draft ready.\", \"draft\": {\"title\": \"Export\"}}\nThanks";
    let reply = parse_reply(text).expect("unbalanced prose");
    assert_eq!(reply.draft.expect("draft").title, "Export");
}

#[test]
fn reads_a_fenced_json_reply_after_braced_prose() {
    let text = "I used {markdown} for the body:\n\
                ```json\n{\"reply\": \"Draft ready.\", \"draft\": {\"title\": \"Export\"}}\n```\n\
                Tell me if you want changes.";
    let reply = parse_reply(text).expect("braced fenced reply");
    assert_eq!(reply.reply, "Draft ready.");
    assert_eq!(reply.draft.expect("draft").title, "Export");
}

#[test]
fn prefers_the_last_json_object_when_an_example_comes_first() {
    let text = "Example: {\"reply\": \"Like this.\", \"draft\": {\"title\": \"Example\"}}\n\
                Final answer:\n\
                {\"reply\": \"Draft ready.\", \"draft\": {\"title\": \"Export CSV\"}}";
    let reply = parse_reply(text).expect("example then final");
    assert_eq!(reply.reply, "Draft ready.");
    assert_eq!(reply.draft.expect("draft").title, "Export CSV");
}

#[test]
fn reads_an_envelope_after_braces_in_the_prose() {
    let text = "Here it is {as JSON}:\n\
                {\"agent\":\"task-intake\",\"session\":null,\"patches\":[],\
                \"messages\":[\"{\\\"reply\\\": \\\"Which scope?\\\", \\\"draft\\\": null}\"]}";
    let reply = parse_reply(text).expect("envelope in prose");
    assert_eq!(reply.reply, "Which scope?");
    assert!(reply.draft.is_none());
}

#[test]
fn keeps_a_braced_non_reply_as_a_plain_reply() {
    let text = "Use {\"title\": \"Example\"} as the shape; I need one more detail.";
    let reply = parse_reply(text).expect("plain");
    assert_eq!(reply.reply, text);
    assert!(reply.draft.is_none());
}

#[test]
fn reads_the_reply_inside_an_agent_contract_envelope() {
    let text = r#"{"agent":"task-intake","session":null,"patches":[],"messages":[{"reply":"Which scope?","draft":null}],"narrative":"Read STATUS.md"}"#;
    let reply = parse_reply(text).expect("envelope");
    assert_eq!(reply.reply, "Which scope?");
    assert!(reply.draft.is_none());
}

#[test]
fn reads_a_draft_inside_an_envelope_with_string_messages() {
    let text = r#"{"agent":"opencode","session":"s","patches":[],"messages":["{\"reply\": \"Draft ready.\", \"draft\": {\"title\": \"Export CSV\", \"subtasks\": [\"Add button\"]}}"]}"#;
    let draft = parse_reply(text).expect("envelope").draft.expect("draft");
    assert_eq!(draft.title, "Export CSV");
    assert_eq!(draft.subtasks, vec!["Add button"]);
}

#[test]
fn envelope_without_a_reply_stays_a_plain_reply() {
    let text = r#"{"agent":"x","session":"s","patches":[],"messages":[{"title":"no reply here"}]}"#;
    let reply = parse_reply(text).expect("plain");
    assert_eq!(reply.reply, text);
    assert!(reply.draft.is_none());
}

#[test]
fn envelope_with_plain_sentences_becomes_the_reply() {
    let text = r#"{"agent":"claude-opus-5-5","session":"task-intake","patches":[],"messages":["First point.","Which scope?"],"narrative":"internal note"}"#;
    let reply = parse_reply(text).expect("plain messages");
    assert_eq!(reply.reply, "First point.\n\nWhich scope?");
    assert!(reply.draft.is_none() && reply.set.is_none());
    assert!(!reply.reply.contains("internal note"));
}

#[test]
fn envelope_with_blank_messages_stays_a_plain_reply() {
    let text = r#"{"agent":"x","session":"s","patches":[],"messages":["  "]}"#;
    assert_eq!(parse_reply(text).expect("plain").reply, text);
}

#[test]
fn rejects_blank_titles_subtasks_and_replies() {
    assert!(parse_reply(r#"{"reply": "x", "draft": {"title": "  "}}"#).is_err());
    assert!(parse_reply(r#"{"reply": "x", "draft": {"title": "ok", "subtasks": [" "]}}"#).is_err());
    assert!(parse_reply(r#"{"reply": " ", "draft": null}"#).is_err());
}

#[test]
fn validates_the_transcript_shape() {
    assert!(validate_messages(&[]).is_err());
    assert!(validate_messages(&[user("idea"), assistant("question")]).is_err());
    assert!(validate_messages(&[user("   ")]).is_err());
    assert!(validate_messages(&[user("idea")]).is_ok());
    let long = vec![user("idea"); MAX_MESSAGES + 1];
    assert!(validate_messages(&long).is_err());
    assert!(validate_messages(&[user(&"x".repeat(MAX_MESSAGE_BYTES + 1))]).is_err());
}

#[test]
fn prompt_keeps_the_transcript_in_order() {
    let prompt = build_prompt(
        &[user("Add export"), assistant("Which format?"), user("CSV")],
        &[],
    );
    let first = prompt.find("User: Add export").expect("first");
    let second = prompt.find("Assistant: Which format?").expect("second");
    let third = prompt.find("User: CSV").expect("third");
    assert!(first < second && second < third);
    assert!(prompt.contains("ONLY one JSON object"));
}

#[test]
fn the_shared_fixture_matches_the_rust_reply() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../fixtures/contracts/task-intake.json"
    ))
    .expect("fixture");
    let reply: IntakeReply = serde_json::from_value(fixture["reply"].clone()).expect("reply");
    let start: IntakeStart = serde_json::from_value(fixture["start"].clone()).expect("start");
    let asking: IntakeReply =
        serde_json::from_value(fixture["questionReply"].clone()).expect("question");
    let follow_up: IntakeReply =
        serde_json::from_value(fixture["followUpReply"].clone()).expect("follow-up");
    assert_eq!(start.agent, "fluid");
    assert_eq!(reply.draft.expect("draft").title, "Add export");
    assert!(
        reply.questions.is_empty(),
        "older answers still have no questions"
    );
    assert!(asking.draft.is_none() && asking.set.is_none());
    let question = asking.questions.first().expect("question");
    assert_eq!(question.id, "export-details");
    assert_eq!(question.items[0].options[0].label, "Task board");
    assert!(follow_up.questions.is_empty());
    assert_eq!(
        follow_up.draft.expect("draft").title,
        "Add CSV export to the Board"
    );
}
