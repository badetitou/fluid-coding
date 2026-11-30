use super::parse::{
    document_response, event_stream_text, parse_json, strip_thinking, to_agent_response,
};
use super::*;
use fluid_core::TrustMode;
use serde_json::Value;

fn request(trust: TrustMode) -> AgentRequest {
    AgentRequest {
        model: None,
        attachments: Vec::new(),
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
        None,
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
        None,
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
    let response = execute(&request(trust), &config, None).expect("echo succeeds");
    response.messages.join("\n")
}

#[test]
fn a_task_worktree_in_auto_mode_gets_the_provider_flags_before_the_prompt() {
    let root = std::env::temp_dir();
    let output = echo_args(TrustMode::Auto, Some(Workdir::TaskWorktree(root)));
    // Claude runs print the stream format (ADR-0040 flags follow it), then the prompt.
    assert!(
        output.starts_with(
            "--output-format stream-json --verbose --include-partial-messages --permission-mode acceptEdits --allowedTools=Bash You are an agent"
        ),
        "{output}"
    );
    assert!(output.contains("isolated git worktree"), "{output}");
}

#[test]
fn the_main_checkout_never_gets_write_flags() {
    let root = std::env::temp_dir();
    let output = echo_args(TrustMode::Auto, Some(Workdir::Project(root)));
    assert!(
        output.starts_with(
            "--output-format stream-json --verbose --include-partial-messages You are an agent"
        ),
        "{output}"
    );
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

#[test]
fn messages_given_as_objects_with_text_are_unwrapped() {
    // Seen in the agent chat: each message was `{"kind", "text"}`, so the raw JSON was shown.
    let answer = r#"{"agent":"opencode","session":"ses_2","patches":[],"messages":[{"kind":"change","text":"Added bye"},{"kind":"check","text":"cargo test: PASS"}],"narrative":"Done."}"#;
    let response = answer_response(answer, &request(TrustMode::Propose), &config("unused"));
    assert_eq!(response.messages, ["Added bye", "cargo test: PASS"]);
    assert_eq!(response.narrative.as_deref(), Some("Done."));
}

#[test]
fn an_answer_object_after_narration_on_the_same_line_parses() {
    let answer = r#"I'll commit the change now.{"agent":"opencode","messages":[{"kind":"delivery","text":"Pushed"}],"patches":[]}"#;
    let value = parse_json(answer, "fluid").expect("trailing object");
    assert_eq!(value["messages"][0]["text"], "Pushed");
    let response = answer_response(answer, &request(TrustMode::Propose), &config("unused"));
    assert_eq!(response.messages, ["Pushed"]);
}

#[test]
fn a_message_without_text_is_an_error_not_a_raw_envelope() {
    let value = serde_json::json!({ "messages": [{ "kind": "check" }] });
    assert!(to_agent_response(&value, &request(TrustMode::Propose), "opencode").is_err());
}

#[tokio::test]
async fn a_stopped_run_settles_as_stopped_by_the_user() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("fluid-cli-stop-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    // A stand-in agent that never answers: it replaces itself with `sleep`, so the test waits for nothing else.
    let script = dir.join("slow-agent");
    std::fs::write(&script, "#!/bin/sh\nexec sleep 30\n").expect("script");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    let conversation = "chat-cli-stop-test";
    let mut request = request(TrustMode::Propose);
    request.conversation_id = Some(conversation.into());
    let command = script.to_string_lossy().to_string();
    let running = tokio::spawn(run(request, config(&command), None));
    let mut stopped = false;
    for _ in 0..250 {
        if stop_run(conversation) {
            stopped = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert!(stopped, "the run never registered");
    let error = running
        .await
        .expect("join")
        .expect_err("a stopped run fails");
    assert_eq!(error.message, STOPPED_BY_USER);
    let _ = std::fs::remove_dir_all(dir);
}

/// Records every progress event a run reports, in order.
#[derive(Default)]
struct Recorder(std::sync::Mutex<Vec<fluid_core::AgentEvent>>);

impl fluid_core::AgentProgress for Recorder {
    fn emit(&self, event: fluid_core::AgentEvent) {
        self.0.lock().expect("recorder").push(event);
    }
}

#[cfg(unix)]
#[test]
fn a_streaming_claude_run_reports_progress_and_settles_on_its_result() {
    use std::os::unix::fs::PermissionsExt;

    // A stand-in for `claude` that prints the stream format: text, a tool call and its result, then
    // the result event that carries the answer contract.
    let script = std::env::temp_dir().join(format!("fluid-stream-{}.sh", std::process::id()));
    std::fs::write(
        &script,
        r#"#!/bin/sh
cat <<'EOF_STREAM'
{"type":"system","subtype":"init"}
{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Reading the parser."}}}
{"type":"assistant","message":{"content":[{"type":"tool_use","id":"toolu_9","name":"Read","input":{"file_path":"src/parser.ts"}}]}}
{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"toolu_9","content":"export const x = 1;"}]}}
{"type":"result","subtype":"success","is_error":false,"result":"{\"messages\":[\"Parser read.\"],\"patches\":[]}"}
EOF_STREAM
"#,
    )
    .expect("write stand-in");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))
        .expect("make it executable");

    let recorder = Arc::new(Recorder::default());
    let progress: Arc<dyn fluid_core::AgentProgress> = recorder.clone();
    let response = execute(
        &request(TrustMode::Propose),
        &config(script.to_str().expect("utf-8 path")),
        Some(progress.as_ref()),
    );
    std::fs::remove_file(&script).ok();
    let response = response.expect("stand-in succeeds");

    let events = recorder.0.lock().expect("recorder").clone();
    assert!(events.contains(&fluid_core::AgentEvent::Text("Reading the parser.".into())));
    assert!(events.iter().any(|event| matches!(
        event,
        fluid_core::AgentEvent::ToolStarted(tool) if tool.name == "Read" && tool.summary == "src/parser.ts"
    )));
    assert!(events.contains(&fluid_core::AgentEvent::ToolFinished {
        id: "toolu_9".into(),
        status: fluid_core::ToolStatus::Done,
        output: Some("export const x = 1;".into()),
    }));
    // The settled answer is the contract's messages, not the raw result envelope.
    assert_eq!(response.messages, ["Parser read."]);
}

#[cfg(unix)]
#[test]
fn an_opencode_run_reports_its_sub_agent_from_the_exported_session() {
    use std::os::unix::fs::PermissionsExt;

    // A stand-in for `opencode`: `session export <id>` prints the child session, any other call
    // prints the run's event stream, which starts a sub-agent in session `ses_child`.
    let script = std::env::temp_dir().join(format!("fluid-opencode-{}.sh", std::process::id()));
    std::fs::write(
        &script,
        r#"#!/bin/sh
if [ "$1" = "session" ]; then
cat <<'EOF_EXPORT'
{"messages":[{"type":"assistant","content":[{"type":"text","text":"hello probe"}]}]}
EOF_EXPORT
exit 0
fi
cat <<'EOF_STREAM'
{"type":"tool_use","part":{"id":"call_sub","tool":"subagent","state":{"status":"completed","input":{"description":"Read note.txt"},"output":"started","metadata":{"metadata":{"sessionID":"ses_child"}}}}}
{"type":"text","part":{"text":"done"}}
EOF_STREAM
"#,
    )
    .expect("write stand-in");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))
        .expect("make it executable");

    let recorder = Arc::new(Recorder::default());
    let progress: Arc<dyn fluid_core::AgentProgress> = recorder.clone();
    let mut cfg = config(script.to_str().expect("utf-8 path"));
    cfg.provider_id = "opencode".into();
    let response = execute(&request(TrustMode::Propose), &cfg, Some(progress.as_ref()));
    std::fs::remove_file(&script).ok();
    let response = response.expect("stand-in succeeds");

    let events = recorder.0.lock().expect("recorder").clone();
    assert!(events.contains(&fluid_core::AgentEvent::Nested {
        parent: "call_sub".into(),
        event: Box::new(fluid_core::AgentEvent::Text("hello probe".into())),
    }));
    assert_eq!(response.messages, ["done"]);
}

#[test]
fn only_the_opencode_cli_streams_through_its_server() {
    let mut opencode = config("opencode run --format json");
    opencode.provider_id = "opencode".into();
    assert!(streams_through_server(&opencode));
    opencode.command = "/usr/local/bin/opencode run --format json".into();
    assert!(streams_through_server(&opencode));
    // A command the user pointed at another program keeps the plain command path.
    opencode.command = "/bin/echo run --format json".into();
    assert!(!streams_through_server(&opencode));
    let claude = config("claude -p");
    assert!(!streams_through_server(&claude));
}

#[test]
fn ollama_text_after_a_thinking_block_is_the_answer() {
    let stdout =
        "Thinking...\nThe user wants two fruits.\n...done thinking.\n\nApple and banana.\n";
    assert_eq!(strip_thinking(stdout), "Apple and banana.");
    assert_eq!(strip_thinking("<think>hm</think>\nPear."), "Pear.");
    assert_eq!(strip_thinking("Plain answer."), "Plain answer.");
    let response = document_response(stdout, &request(TrustMode::Propose), &config("unused"));
    assert_eq!(response.messages, ["Apple and banana."]);
    assert_eq!(response.agent, "claude");
}

#[test]
fn ollama_stdout_that_does_not_fit_the_contract_becomes_a_text_answer() {
    // Seen from `ollama run qwen3.5:9b-mlx`: messages as chat turns, so no `text` per item.
    let chat_turns = "Thinking...\nno files\n...done thinking.\n\n```json\n{\n  \"agent\": \"fluid\",\n  \"patches\": [],\n  \"messages\": [{\"role\": \"user\", \"content\": \"Name two fruits.\"}]\n}\n```";
    // A thinking block that quotes JSON-looking values, with no object in the answer.
    let non_object = "Thinking...\n[]\n...done thinking.\n[\"apple\", \"banana\"]";
    // Hallucinated patches that do not deserialize.
    let bad_patches = r#"{"messages":["Apple, banana"],"patches":[{"files":"README.md"}]}"#;
    for stdout in [chat_turns, non_object, bad_patches] {
        let response = document_response(stdout, &request(TrustMode::Propose), &config("unused"));
        assert_eq!(response.messages.len(), 1, "{stdout}");
        assert!(!response.messages[0].starts_with("Thinking..."), "{stdout}");
        assert!(response.patches.is_empty());
    }
    let valid = document_response(
        &output().to_string(),
        &request(TrustMode::Propose),
        &config("unused"),
    );
    assert_eq!(valid.patches.len(), 1);
}

#[test]
fn a_single_string_message_is_the_answer() {
    // Seen from `ollama run qwen3.5:9b-mlx`: `messages` was one string, not a list.
    let stdout = "{\"agent\": \"fluid\", \"patches\": [], \"messages\": \"Apple and Banana.\"}";
    let response = document_response(stdout, &request(TrustMode::Propose), &config("unused"));
    assert_eq!(response.messages, ["Apple and Banana."]);
}

#[test]
fn a_thinking_only_stdout_is_kept_rather_than_emptied() {
    let stdout = "Thinking...\nstill deciding\n...done thinking.";
    let response = document_response(stdout, &request(TrustMode::Propose), &config("unused"));
    assert_eq!(response.messages, [stdout]);
}
