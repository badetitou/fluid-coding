//! What the AI review keeps off the wire and off the screen (#319 review): secret-looking files are never
//! sent, and what the model writes cannot hide or reorder text for the reviewer.

use super::{
    AiReviewBudget, AiReviewError, AssembleInput, assemble, build_prompt, parse_answer,
    select_diff,
    test_support::{files, modified},
};

fn run(patches: &[String], answer: &str) -> crate::plugins::result_shapes::PluginFindings {
    let all = files(patches);
    let budget = AiReviewBudget::default();
    let selection = select_diff(&all, None, &budget).expect("selection");
    let rates = Default::default();
    let input = AssembleInput {
        files: &all,
        selection: &selection,
        budget: &budget,
        rule_rates: &rates,
    };
    assemble(parse_answer(answer).expect("parsed"), &input)
}

fn item(path: &str, message: &str) -> String {
    let message = serde_json::to_string(message).expect("json");
    format!(r#"{{"rule":"correctness","path":"{path}","line":11,"message":{message}}}"#)
}

#[test]
fn secret_looking_files_are_never_in_the_text_that_is_sent_and_are_counted() {
    let all = files(&[
        modified("src/a.rs"),
        modified("config/.env.local"),
        modified("keys/server.pem"),
    ]);
    let selection = select_diff(&all, None, &AiReviewBudget::default()).expect("selection");
    assert_eq!(selection.sent_paths, ["src/a.rs"]);
    assert_eq!(
        (selection.readable_files, selection.secret_left_out),
        (1, 2)
    );
    for secret in [".env", "server.pem", "keys/", "config/"] {
        assert!(!selection.text.contains(secret), "{secret}");
        assert!(!build_prompt(&selection, 40).contains(secret), "{secret}");
    }
}

#[test]
fn a_change_of_only_secret_looking_files_has_nothing_to_send() {
    let all = files(&[modified(".env"), modified("id_rsa")]);
    assert_eq!(
        select_diff(&all, None, &AiReviewBudget::default()),
        Err(AiReviewError::NoChanges)
    );
}

#[test]
fn the_answer_says_how_many_secret_looking_files_were_left_out_and_cannot_anchor_on_them() {
    let patches = [modified("src/a.rs"), modified(".env.production")];
    let answer = format!(
        r#"{{"findings":[{},{}]}}"#,
        item("src/a.rs", "real"),
        item(".env.production", "guessed")
    );
    let found = run(&patches, &answer);
    assert!(
        found.scope.contains("1 secret-looking file left out"),
        "{}",
        found.scope
    );
    assert_eq!(found.shown, 1);
    assert_eq!(found.findings[0].annotation.path, "src/a.rs");
    assert_eq!(found.dropped.expect("dropped").ungrounded, 1);
}

#[test]
fn invisible_format_characters_are_removed_from_what_the_reviewer_reads() {
    let hostile = "safe\u{202E}gnirts\u{200B}hidden\u{2066}x\u{2069}\u{FEFF} end\u{00AD}";
    let found = run(
        &[modified("src/a.rs")],
        &format!(r#"{{"findings":[{}]}}"#, item("src/a.rs", hostile)),
    );
    let label = &found.findings[0].annotation.label;
    assert_eq!(label, "safegnirtshiddenx end");
    assert!(
        !label
            .chars()
            .any(|c| matches!(c, '\u{202E}' | '\u{200B}' | '\u{FEFF}' | '\u{2066}'))
    );
}
