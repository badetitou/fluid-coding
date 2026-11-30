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
    assert_eq!(start.agent, "fluid");
    assert_eq!(reply.draft.expect("draft").title, "Add export");
    let questions: IntakeReply =
        serde_json::from_value(fixture["questionReply"].clone()).expect("question reply");
    let items = &questions.questions.expect("questions")[0].items;
    assert_eq!(items[0].key, "screen");
    assert_eq!(items[0].options[0].label, "Task board");
    assert!(items[0].multiple && items[0].custom);
    assert!(questions.draft.is_none() && questions.set.is_none());
}

fn question_reply(item: &str) -> String {
    format!(
        "{{\"reply\": \"Which screen?\", \"questions\": [{{\"id\": \"q1\", \"items\": [{item}]}}], \"draft\": null, \"set\": null}}"
    )
}

const ITEM: &str = "{\"key\": \"screen\", \"header\": \" Screen \", \"question\": \" Which screen? \", \"multiple\": true, \"custom\": true, \"options\": [{\"value\": \"board\", \"label\": \"Board\"}, {\"value\": \"home\", \"label\": \"Home\"}]}";

#[test]
fn reads_a_contract_question_without_a_draft() {
    let reply = parse_reply(&question_reply(ITEM)).expect("question");
    let questions = reply.questions.expect("questions");
    let item = &questions[0].items[0];
    assert_eq!(questions[0].id, "q1");
    assert_eq!(item.key, "screen");
    assert_eq!(item.header, "Screen");
    assert_eq!(item.question, "Which screen?");
    assert!(item.multiple && item.custom);
    assert_eq!(item.options.len(), 2);
    assert!(reply.draft.is_none() && reply.set.is_none());
}

#[test]
fn rejects_question_shapes_the_ui_cannot_answer() {
    assert!(
        parse_reply(r#"{"reply": "x", "questions": [], "draft": null}"#)
            .expect("empty questions")
            .questions
            .is_none()
    );
    let three_cards = format!(
        "{{\"reply\": \"x\", \"questions\": [{{\"id\":\"a\",\"items\":[{ITEM}]}}, {{\"id\":\"b\",\"items\":[{ITEM}]}}, {{\"id\":\"c\",\"items\":[{ITEM}]}}]}}"
    );
    assert!(parse_reply(&three_cards).is_err(), "more than two cards");
    let duplicate_keys = format!(
        "{{\"reply\": \"x\", \"questions\": [{{\"id\":\"a\",\"items\":[{ITEM},{ITEM}]}}]}}"
    );
    assert!(parse_reply(&duplicate_keys).is_err(), "duplicate item keys");
    let duplicate_ids = format!(
        "{{\"reply\": \"x\", \"questions\": [{{\"id\":\"same\",\"items\":[{ITEM}]}}, {{\"id\":\"same\",\"items\":[{ITEM}]}}]}}"
    );
    assert!(
        parse_reply(&duplicate_ids).is_err(),
        "duplicate question ids"
    );
    let one_option = "{\"reply\":\"x\",\"questions\":[{\"id\":\"a\",\"items\":[{\"key\":\"k\",\"question\":\"q\",\"options\":[{\"value\":\"only\",\"label\":\"Only\"}]}]}]}";
    assert!(parse_reply(one_option).is_err(), "fewer than two options");
    let six_options = "{\"reply\":\"x\",\"questions\":[{\"id\":\"a\",\"items\":[{\"key\":\"k\",\"question\":\"q\",\"options\":[{\"value\":\"1\",\"label\":\"1\"},{\"value\":\"2\",\"label\":\"2\"},{\"value\":\"3\",\"label\":\"3\"},{\"value\":\"4\",\"label\":\"4\"},{\"value\":\"5\",\"label\":\"5\"},{\"value\":\"6\",\"label\":\"6\"}]}]}]}";
    assert!(parse_reply(six_options).is_err(), "more than five options");
    let with_draft = format!(
        "{{\"reply\": \"x\", \"questions\": [{{\"id\": \"a\", \"items\": [{ITEM}]}}], \"draft\": {{\"title\": \"Too early\"}}}}"
    );
    assert!(
        parse_reply(&with_draft).is_err(),
        "a question turn cannot propose a draft"
    );
}

#[test]
fn prompt_asks_for_contract_questions_with_explicit_flags() {
    let prompt = build_prompt(&[user("Add export")], &[]);
    assert!(prompt.contains("\"questions\""));
    assert!(prompt.contains("2 to 5 options"));
    assert!(prompt.contains("\"custom\" true"));
    assert!(prompt.contains("\"multiple\" true"));
    assert!(prompt.contains("\"draft\" and \"set\" null"));
}
