use super::*;

fn user(content: &str) -> IntakeMessage {
    IntakeMessage {
        role: IntakeRole::User,
        content: content.into(),
    }
}

#[test]
fn reads_a_set_of_linked_issues_without_a_parent() {
    let text = r#"{"reply": "Two issues.", "draft": null, "set": [
        {"ref": "a", "title": " Add export ", "body": "", "related": ["b"]},
        {"ref": "b", "title": "Test export", "parent": null}
    ]}"#;
    let reply = parse_reply(text).expect("set");
    let set = reply.set.expect("set present");
    assert_eq!(set[0].item_ref, "a");
    assert_eq!(set[0].title, "Add export");
    assert_eq!(set[0].related, vec!["b"]);
    assert!(set[1].parent.is_none());
    assert!(reply.draft.is_none());
}

#[test]
fn reads_a_parent_with_child_issues() {
    let text = r#"{"reply": "Parent and children.", "draft": null, "set": [
        {"ref": "p", "title": "Export", "body": "Context"},
        {"ref": "c", "title": "CSV button", "parent": "p"}
    ]}"#;
    let set = parse_reply(text).expect("set").set.expect("set present");
    assert_eq!(set[1].parent.as_deref(), Some("p"));
}

#[test]
fn an_empty_set_is_no_set() {
    let reply = parse_reply(r#"{"reply": "Cleared.", "draft": null, "set": []}"#).expect("reply");
    assert!(reply.set.is_none());
}

#[test]
fn a_reply_without_a_set_field_still_parses() {
    let reply = parse_reply(r#"{"reply": "Which scope?", "draft": null}"#).expect("reply");
    assert!(reply.set.is_none());
}

#[test]
fn rejects_a_reply_that_fills_both_a_draft_and_a_set() {
    let text =
        r#"{"reply": "x", "draft": {"title": "One"}, "set": [{"ref": "a", "title": "Two"}]}"#;
    assert!(parse_reply(text).is_err());
}

#[test]
fn rejects_a_set_with_a_dangling_parent() {
    let text =
        r#"{"reply": "x", "draft": null, "set": [{"ref": "a", "title": "A", "parent": "ghost"}]}"#;
    assert!(parse_reply(text).is_err());
}

#[test]
fn prompt_carries_the_current_set_so_the_agent_can_edit_it() {
    let current = vec![IntakeSetItem {
        item_ref: "a".into(),
        title: "Add export".into(),
        body: String::new(),
        parent: None,
        related: Vec::new(),
    }];
    let prompt = build_prompt(&[user("Also a CSV button")], &current);
    assert!(prompt.contains("Current set:"));
    assert!(prompt.contains("\"title\":\"Add export\""));
    assert!(prompt.contains("return the whole resulting set"));
    assert!(prompt.contains("\"set\""));
}

#[test]
fn prompt_without_a_current_set_omits_the_edit_section() {
    let prompt = build_prompt(&[user("Add export")], &[]);
    assert!(!prompt.contains("Current set:"));
}
