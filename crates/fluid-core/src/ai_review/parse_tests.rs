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

/// Each of these cost seconds to minutes with a scan to the end of the text from every opener (80 KB of
/// `{` took 20 s). The bound is generous for a debug build on a slow machine; it still catches a regression.
#[test]
fn hostile_text_is_read_in_linear_time() {
    let start = std::time::Instant::now();
    for hostile in [
        "{".repeat(100_000),
        "[".repeat(100_000),
        format!("{}{}", "[".repeat(100), "1,".repeat(100_000)),
        "[{".repeat(50_000),
        format!("{}{}", r#"{"a":"#.repeat(20_000), "1"),
    ] {
        assert!(matches!(
            parse_answer(&hostile),
            Err(AiReviewError::UnparseableAnswer(_))
        ));
    }
    assert!(
        start.elapsed() < std::time::Duration::from_secs(10),
        "took {:?}",
        start.elapsed()
    );
}

#[test]
fn an_answer_over_the_cap_is_refused_before_it_is_read() {
    let padding = " ".repeat(MAX_ANSWER_BYTES);
    let text = format!("{}{padding}", wrap(ONE));
    let Err(AiReviewError::UnparseableAnswer(why)) = parse_answer(&text) else {
        panic!("over the cap must be refused");
    };
    assert!(why.contains("KiB"), "{why}");
    assert!(parse_answer(&wrap(ONE)).is_ok());
}

#[test]
fn a_real_answer_after_hostile_openers_is_still_found() {
    let text = format!("{}\n{}", "{[".repeat(5_000), wrap(ONE));
    assert_eq!(parse_answer(&text).expect("parsed").items.len(), 1);
}
