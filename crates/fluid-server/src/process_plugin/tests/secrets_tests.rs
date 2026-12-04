//! The account's token reaches the plugin in the params of the call, and nowhere else: not argv,
//! not env, not a log line, not an error body.

use fluid_core::{ForgeError, ForgePort};
use serde_json::Value;

use super::{
    capture,
    forge_tests::{ALL, TOKEN, credentials, forge},
    temp_path,
};

#[tokio::test]
async fn the_token_is_in_the_params_and_not_in_argv_or_env() {
    let dump = temp_path("dump.json");
    let dump_arg = dump.to_string_lossy().into_owned();
    let forge = forge(&["dump", &dump_arg], ALL);
    forge
        .list_reviews(&credentials(), None)
        .await
        .expect("list");
    let seen: Value =
        serde_json::from_str(&std::fs::read_to_string(&dump).expect("dump")).expect("json");
    assert_eq!(seen["token"], TOKEN, "the plugin got it in the params");
    assert!(!seen["argv"].to_string().contains(TOKEN), "argv");
    assert!(!seen["env"].to_string().contains(TOKEN), "env");
    let _ = std::fs::remove_file(dump);
}

fn assert_clean(error: &ForgeError, logs: &str) {
    for text in [
        error.to_string(),
        error.message(),
        format!("{error:?}"),
        logs.to_string(),
    ] {
        assert!(!text.contains(TOKEN), "the token leaked: {text}");
    }
}

#[tokio::test]
async fn an_error_message_and_stderr_that_hold_the_token_are_redacted() {
    let (logs, _guard) = capture();
    let forge = forge(&["leak"], ALL);
    let error = forge
        .list_reviews(&credentials(), None)
        .await
        .expect_err("the plugin refuses");
    assert_clean(&error, &logs.text());
    assert!(error.to_string().contains("***"), "{error}");
    assert!(
        error.to_string().contains("process_rpc") || error.to_string().contains("error -32000")
    );
    // The stderr line is logged (truncated), with the token hidden.
    assert!(
        logs.text().contains("rejecting token ***"),
        "{}",
        logs.text()
    );
}

#[tokio::test]
async fn a_protocol_error_line_that_holds_the_token_is_redacted() {
    let (logs, _guard) = capture();
    let forge = forge(&["leakline"], ALL);
    let error = forge
        .list_reviews(&credentials(), None)
        .await
        .expect_err("not JSON");
    assert_clean(&error, &logs.text());
    assert!(error.to_string().contains("token=***"), "{error}");
}

#[tokio::test]
async fn credentials_never_print_their_token() {
    let text = format!("{:?}", credentials());
    assert!(!text.contains(TOKEN));
}
