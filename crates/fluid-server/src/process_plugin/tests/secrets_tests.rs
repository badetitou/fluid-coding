//! The account's token reaches the plugin in the params of the call, and nowhere else: not argv,
//! not env, not a log line, not an error body.

use fluid_core::{ForgeError, ForgePort};
use serde_json::Value;

use crate::process_spawn::allowed_env;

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
async fn a_token_across_the_stderr_cut_does_not_leak_as_a_prefix() {
    let (logs, _guard) = capture();
    let error = forge(&["leakcut"], ALL)
        .list_reviews(&credentials(), None)
        .await
        .expect_err("the plugin dies");
    for text in [error.to_string(), logs.text()] {
        // No whole token and no prefix of it (`fixt...`): stderr is redacted before it is cut.
        assert!(
            !text.contains("fixt"),
            "a prefix of the token leaked: {text}"
        );
        assert!(text.contains("***"), "{text}");
    }
}

#[tokio::test]
async fn a_token_across_the_snippet_cut_does_not_leak_as_a_prefix() {
    let error = forge(&["leaklinecut"], ALL)
        .list_reviews(&credentials(), None)
        .await
        .expect_err("not JSON");
    let text = error.to_string();
    assert!(
        text.contains("process") || text.contains("protocol"),
        "{text}"
    );
    assert!(
        !text.contains("fixt"),
        "a prefix of the token leaked: {text}"
    );
    assert!(text.contains("***"), "{text}");
}

#[test]
fn a_plugin_inherits_an_allowlist_not_the_servers_environment() {
    let server_env = [
        ("GITHUB_TOKEN", "ghp_secret"),
        ("OPENAI_API_KEY", "sk-secret"),
        ("HOME", "/home/u"),
        ("USER", "u"),
        ("LOGNAME", "u"),
        ("LANG", "en_US.UTF-8"),
        ("LC_ALL", "C"),
        ("TMPDIR", "/tmp"),
        ("PATH", "/bin"),
    ]
    .map(|(k, v)| (k.to_string(), v.to_string()));
    let kept: Vec<String> = allowed_env(server_env.into_iter())
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    assert_eq!(
        kept,
        ["HOME", "USER", "LOGNAME", "LANG", "LC_ALL", "TMPDIR"]
    );
}

#[tokio::test]
async fn a_spawned_plugin_does_not_see_the_test_servers_variables() {
    // `cargo test` sets CARGO_* variables on this process; a real plugin must not receive them,
    // and must receive what its manifest declares.
    assert!(std::env::var_os("CARGO_MANIFEST_DIR").is_some());
    let dump = temp_path("env.json");
    let dump_arg = dump.to_string_lossy().into_owned();
    let forge = forge(&["dump", &dump_arg], ALL);
    forge
        .list_reviews(&credentials(), None)
        .await
        .expect("list");
    let seen: Value =
        serde_json::from_str(&std::fs::read_to_string(&dump).expect("dump")).expect("json");
    let env = seen["env"].as_object().expect("env");
    assert!(env.keys().all(|key| !key.starts_with("CARGO")), "{env:?}");
    assert!(env.contains_key("PATH"));
    let _ = std::fs::remove_file(dump);
}

#[tokio::test]
async fn credentials_never_print_their_token() {
    let text = format!("{:?}", credentials());
    assert!(!text.contains(TOKEN));
}
