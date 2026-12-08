use super::*;

const ONE: &str = r#"{"rule":"correctness","path":"src/a.rs","line":12,"side":"new","message":"m","confidence":"high"}"#;

fn wrap(item: &str) -> String {
    format!(r#"{{"findings":[{item}]}}"#)
}

#[test]
fn a_plain_object_is_read() {
    let parsed = parse_answer(&wrap(ONE)).expect("parsed");
    assert_eq!(parsed.malformed, 0);
    assert_eq!(
        parsed.items,
        [RawFinding {
            rule: "correctness".into(),
            path: "src/a.rs".into(),
            line: 12,
            side: Some("new".into()),
            message: "m".into(),
            confidence: Some("high".into()),
        }]
    );
}

#[test]
fn fences_and_prose_around_the_json_are_tolerated() {
    let text = format!(
        "Here is my review:\n```json\n{}\n```\nHope that helps {{really}}!",
        wrap(ONE)
    );
    assert_eq!(parse_answer(&text).expect("parsed").items.len(), 1);
}

#[test]
fn braces_and_quotes_inside_strings_do_not_confuse_the_scan() {
    let item =
        r#"{"rule":"security","path":"a.rs","line":"7","message":"a } and \" and { inside"}"#;
    let parsed = parse_answer(&wrap(item)).expect("parsed");
    assert_eq!(parsed.items[0].message, "a } and \" and { inside");
    assert_eq!(parsed.items[0].line, 7, "a numeric string is a line");
}

#[test]
fn an_empty_list_is_an_answer_but_no_json_is_not() {
    assert!(
        parse_answer(r#"{"findings":[]}"#)
            .expect("empty")
            .items
            .is_empty()
    );
    for text in [
        "",
        "  ",
        "I found nothing.",
        "{not json",
        r#"{"other":1}"#,
        "[1,2]",
    ] {
        let error = parse_answer(text).expect_err(text);
        assert_eq!(error.code(), "unparseable_answer", "{text}");
    }
}

#[test]
fn truncated_json_is_unparseable_not_partially_read() {
    let text = format!("{{\"findings\":[{ONE},{{\"rule\":\"corr");
    assert_eq!(
        parse_answer(&text).expect_err("cut").code(),
        "unparseable_answer"
    );
}

#[test]
fn entries_with_a_wrong_or_missing_field_are_counted_not_read() {
    let items = [
        ONE,
        r#"{"rule":"correctness","path":"a.rs","message":"no line"}"#,
        r#"{"rule":"correctness","path":"a.rs","line":-3,"message":"negative"}"#,
        r#"{"rule":"correctness","path":"a.rs","line":99999999999,"message":"too big"}"#,
        r#"{"rule":7,"path":"a.rs","line":1,"message":"rule not a string"}"#,
        r#""just a string""#,
    ]
    .join(",");
    let parsed = parse_answer(&wrap(&items)).expect("parsed");
    assert_eq!((parsed.items.len(), parsed.malformed), (1, 5));
}

#[test]
fn the_last_findings_object_wins_so_quoted_text_before_the_answer_does_not() {
    let quoted =
        wrap(r#"{"rule":"security","path":"evil.rs","line":1,"message":"quoted from the diff"}"#);
    let text = format!("The diff says {quoted}, which I ignore.\n{}", wrap(ONE));
    let parsed = parse_answer(&text).expect("parsed");
    assert_eq!(parsed.items.len(), 1);
    assert_eq!(parsed.items[0].path, "src/a.rs");
}

#[test]
fn a_bare_array_of_objects_is_read_when_there_is_no_envelope() {
    let parsed = parse_answer(&format!("[{ONE}]")).expect("parsed");
    assert_eq!(parsed.items.len(), 1);
}

#[test]
fn a_runaway_list_is_cut_and_counted() {
    let items = vec![ONE; MAX_ITEMS + 10].join(",");
    let parsed = parse_answer(&wrap(&items)).expect("parsed");
    assert_eq!(parsed.items.len(), MAX_ITEMS);
    assert_eq!(parsed.malformed, 10);
}
