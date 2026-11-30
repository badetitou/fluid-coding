use agent_client_protocol::v1::schema::ElicitationSchema;
use fluid_core::AnswerValue;
use serde_json::json;

use super::*;

fn schema() -> ElicitationSchema {
    serde_json::from_value(json!({
        "type": "object",
        "properties": {
            "color": { "type": "string", "title": "Color", "description": "Pick one",
                "oneOf": [ { "const": "red", "title": "Red" }, { "const": "blue", "title": "Blue" } ] },
            "note": { "type": "string" },
            "count": { "type": "integer" },
            "sure": { "type": "boolean" },
            "tags": { "type": "array", "items": { "type": "string", "enum": ["a", "b"] } }
        }
    }))
    .expect("schema")
}

fn answer(pairs: &[(&str, AnswerValue)]) -> QuestionAnswer {
    QuestionAnswer {
        question_id: "q".into(),
        answer: pairs
            .iter()
            .map(|(key, value)| ((*key).to_string(), value.clone()))
            .collect(),
    }
}

#[test]
fn a_form_becomes_one_question_item_per_field() {
    let form = form("q", "Which one?", &schema());
    let items = &form.question.items;
    assert_eq!(items.len(), 5);
    let color = items
        .iter()
        .find(|item| item.key == "color")
        .expect("color");
    assert_eq!(
        (color.header.as_str(), color.question.as_str()),
        ("Color", "Pick one")
    );
    assert_eq!(color.options.len(), 2);
    assert!(!color.multiple && !color.custom);
    let note = items.iter().find(|item| item.key == "note").expect("note");
    assert_eq!(note.question, "Which one?");
    assert!(note.custom && note.options.is_empty());
    let tags = items.iter().find(|item| item.key == "tags").expect("tags");
    assert!(tags.multiple);
    assert_eq!(tags.options.len(), 2);
    let sure = items.iter().find(|item| item.key == "sure").expect("sure");
    assert_eq!(sure.options.len(), 2);
}

#[test]
fn an_answer_is_sent_back_typed_by_its_field() {
    let form = form("q", "m", &schema());
    let content = accept(
        &form,
        &answer(&[
            ("color", AnswerValue::One("red".into())),
            ("count", AnswerValue::One("3".into())),
            ("sure", AnswerValue::One("true".into())),
            ("tags", AnswerValue::Many(vec!["a".into(), "b".into()])),
            ("note", AnswerValue::One("hi".into())),
        ]),
    )
    .content
    .expect("content");
    assert_eq!(
        content["color"],
        ElicitationContentValue::String("red".into())
    );
    assert_eq!(content["count"], ElicitationContentValue::Integer(3));
    assert_eq!(content["sure"], ElicitationContentValue::Boolean(true));
    assert_eq!(
        content["tags"],
        ElicitationContentValue::StringArray(vec!["a".into(), "b".into()])
    );
}

#[test]
fn a_value_that_does_not_fit_its_type_stays_text() {
    let form = form("q", "m", &schema());
    let content = accept(
        &form,
        &answer(&[("count", AnswerValue::One("many".into()))]),
    )
    .content
    .expect("content");
    assert_eq!(
        content["count"],
        ElicitationContentValue::String("many".into())
    );
}

#[tokio::test]
async fn an_answer_reaches_the_run_waiting_under_its_conversation() {
    let mut inbox = Inbox::open(Some("acp-answer-test-open"));
    assert!(answer_question("acp-answer-test-open", answer(&[])));
    assert_eq!(inbox.receiver.recv().await, Some(answer(&[])));
}

#[test]
fn an_answer_for_a_run_that_is_gone_or_has_no_conversation_is_refused() {
    drop(Inbox::open(Some("acp-answer-test-gone")));
    assert!(!answer_question("acp-answer-test-gone", answer(&[])));
    let _inbox = Inbox::open(None);
    assert!(!answer_question("", answer(&[])));
}
