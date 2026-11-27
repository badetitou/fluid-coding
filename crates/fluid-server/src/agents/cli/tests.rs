use super::parse::{event_stream_text, parse_json, to_agent_response};
use super::*;
use fluid_core::TrustMode;
use serde_json::Value;

fn request(trust: TrustMode) -> AgentRequest {
    AgentRequest {
        conversation_id: None,
        task_key: "local:12".into(),
        prompt: "Fix the parser".into(),
        trust,
        files: vec!["src/parser.ts".into()],
        brief: None,
    }
}

fn config(command: &str) -> CliConfig {
    CliConfig {
        plugin_id: "fluid".into(),
        provider_id: "claude".into(),
        label: "Claude".into(),
        command: command.into(),
        cwd: None,
        telemetry: RunTelemetry::disabled(),
    }
}

fn output() -> Value {
    serde_json::json!({
        "agent": "opencode", "session": "session-7", "messages": ["done"], "checkpoint": true,
        "patches": [{ "id": "p1", "taskKey": "local:12", "summary": "parser fix",
            "files": [{ "path": "src/parser.ts", "after": null,
                "hunks": [{ "oldStart": 1, "oldLines": ["old"], "newLines": ["new"] }] }] }]
    })
}

#[test]
fn configured_command_is_split_into_argv_without_a_shell() {
    assert_eq!(
        config("codex exec --json").argv(),
        ["codex", "exec", "--json"]
    );
    assert_eq!(config("codex exec --json").program(), "codex");
}

#[tokio::test]
async fn parses_patches_and_ignores_checkpoint_in_propose_mode() {
    let response = to_agent_response(&output(), &request(TrustMode::Propose), "opencode")
        .expect("valid output");
    assert_eq!(response.session, "session-7");
    assert_eq!(response.patches.len(), 1);
    assert_eq!(response.messages, vec!["done".to_string()]);
}

#[tokio::test]
async fn checkpoint_flag_is_only_an_advisory_message_in_edit_mode() {
    let response =
        to_agent_response(&output(), &request(TrustMode::Edit), "opencode").expect("valid");
    assert_eq!(response.patches.len(), 1);
    assert!(
        response
            .messages
            .contains(&crate::agents::checkpoint_notice())
    );
    assert!(response.patches[0].base_checkpoint.is_none());
}

#[test]
fn rejects_malformed_patches_and_non_json_output() {
    let mut bad = output();
    bad["patches"] = serde_json::json!({ "unexpected": true });
    assert!(to_agent_response(&bad, &request(TrustMode::Propose), "opencode").is_err());
    assert!(parse_json("not json at all", "fluid").is_err());
    let noisy = parse_json("starting...\n{\"agent\":\"x\"}", "fluid").expect("json line");
    assert_eq!(noisy["agent"], "x");
}

#[test]
fn plain_cli_output_becomes_a_message_from_the_selected_provider() {
    let response = execute(
        &request(TrustMode::Propose),
        &config("echo hello from the CLI"),
    )
    .expect("echo succeeds");
    assert_eq!(response.agent, "claude");
    let messages = response.messages;
    assert_eq!(messages.len(), 1);
    assert!(
        messages[0].starts_with("hello from the CLI"),
        "unexpected CLI output: {}",
        messages[0]
    );
    assert!(response.patches.is_empty());
}

#[test]
fn a_missing_program_is_reported_as_a_plugin_error() {
    let error = execute(
        &request(TrustMode::Propose),
        &config("/definitely/not/a/fluid-agent-program --flag"),
    )
    .expect_err("missing program");
    assert_eq!(error.plugin, "fluid");
    assert!(error.message.contains("cannot start"));
}

#[test]
fn opencode_event_stream_yields_the_reply_text() {
    let stdout = concat!(
        r#"{"type":"step_start","sessionID":"ses_1","part":{"type":"step-start"}}"#,
        "\n",
        r#"{"type":"text","sessionID":"ses_1","part":{"type":"text","text":"Hello "}}"#,
        "\n",
        r#"{"type":"text","sessionID":"ses_1","part":{"type":"text","text":"world"}}"#,
        "\n",
        r#"{"type":"step_finish","sessionID":"ses_1","part":{"type":"step-finish","reason":"stop"}}"#,
    );
    assert_eq!(event_stream_text(stdout).as_deref(), Some("Hello world"));
}

#[test]
fn event_stream_without_text_falls_back_to_the_document_contract() {
    let stdout = r#"{"type":"step_finish","part":{"type":"step-finish"}}"#;
    assert_eq!(event_stream_text(stdout), None);
    assert_eq!(event_stream_text("not json"), None);
    assert_eq!(
        event_stream_text(r#"{"agent":"x","messages":["hi"]}"#),
        None
    );
}

#[test]
fn saved_legacy_opencode_command_is_upgraded_to_the_current_flag() {
    use crate::settings::model::upgrade_saved_command;
    assert_eq!(
        upgrade_saved_command("opencode", "opencode run --output-format json"),
        "opencode run --format json"
    );
    assert_eq!(
        upgrade_saved_command("opencode", "opencode run -m fast"),
        "opencode run -m fast"
    );
    assert_eq!(
        upgrade_saved_command("claude", "claude -p --output-format json"),
        "claude -p --output-format json"
    );
}

#[test]
fn opencode_answer_in_the_contract_shape_unwraps_its_messages() {
    // Shape seen in the task chat: the model answered with the one-object contract, and the
    // intake reply is the JSON string inside `messages`.
    let answer = r#"{"agent":"opencode","session":"ses_1","patches":[],"messages":["{\"reply\": \"Two questions?\", \"draft\": null}"],"narrative":null}"#;
    let stdout = format!(
        "{}\n",
        serde_json::json!({ "type": "text", "part": { "type": "text", "text": answer } })
    );
    let text = event_stream_text(&stdout).expect("text event");
    let response = answer_response(&text, &request(TrustMode::Propose), &config("unused"));
    assert_eq!(response.agent, "opencode");
    assert_eq!(response.session, "ses_1");
    assert_eq!(
        response.messages,
        vec![r#"{"reply": "Two questions?", "draft": null}"#.to_string()]
    );
}

#[test]
fn opencode_plain_text_answer_stays_one_message() {
    let response = answer_response(
        "Which screen is affected?",
        &request(TrustMode::Propose),
        &config("unused"),
    );
    assert_eq!(
        response.messages,
        vec!["Which screen is affected?".to_string()]
    );
    assert!(response.patches.is_empty());
}

fn echo_args(trust: TrustMode, cwd: Option<Workdir>) -> String {
    let config = CliConfig {
        cwd,
        ..config("echo")
    };
    let response = execute(&request(trust), &config).expect("echo succeeds");
    response.messages.join("\n")
}

#[test]
fn a_task_worktree_in_auto_mode_gets_the_provider_flags_before_the_prompt() {
    let root = std::env::temp_dir();
    let output = echo_args(TrustMode::Auto, Some(Workdir::TaskWorktree(root)));
    assert!(
        output.starts_with("--permission-mode acceptEdits --allowedTools=Bash You are an agent"),
        "{output}"
    );
    assert!(output.contains("isolated git worktree"), "{output}");
}

#[test]
fn the_main_checkout_never_gets_write_flags() {
    let root = std::env::temp_dir();
    let output = echo_args(TrustMode::Auto, Some(Workdir::Project(root)));
    assert!(output.starts_with("You are an agent"), "{output}");
    assert!(!output.contains("--permission-mode"), "{output}");
    assert!(output.contains("Do not write files"), "{output}");
}

#[test]
fn narration_before_a_pretty_printed_answer_still_parses() {
    let stdout = "I'll start by reading the file.\nDone, committing.\n```json\n{\n  \"agent\": \"opencode\",\n  \"messages\": [\"Added bye\"],\n  \"patches\": []\n}\n```";
    let value = parse_json(stdout, "fluid").expect("trailing object");
    assert_eq!(value["messages"][0], "Added bye");
}

#[test]
fn an_unfenced_trailing_answer_parses_and_text_after_it_is_an_error() {
    let unfenced = "Checks pass.\n{\n  \"messages\": [\"ok\"]\n}";
    assert_eq!(
        parse_json(unfenced, "fluid").expect("object")["messages"][0],
        "ok"
    );
    let trailing = "{\n  \"messages\": [\"ok\"]\n}\nThat is all.";
    assert!(parse_json(trailing, "fluid").is_err());
}
