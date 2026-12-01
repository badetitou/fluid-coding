use super::AcpConfig;
use super::answer::{answer_response, parse_json, to_agent_response};
use crate::telemetry::RunTelemetry;
use fluid_core::{AgentRequest, TrustMode};
use serde_json::Value;

fn request(trust: TrustMode) -> AgentRequest {
    AgentRequest {
        model: None,
        attachments: Vec::new(),
        team: None,
        conversation_id: None,
        task_key: "local:12".into(),
        prompt: "Fix the parser".into(),
        trust,
        files: vec!["src/parser.ts".into()],
        brief: None,
    }
}

fn config(command: &str) -> AcpConfig {
    AcpConfig {
        plugin_id: "fluid".into(),
        provider_id: "claude".into(),
        label: "Claude".into(),
        command: command.into(),
        model: None,
        cwd: None,
        telemetry: RunTelemetry::disabled(),
        run_key: None,
        team_lead: None,
        tool_servers: Vec::new(),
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
fn task_mode_drops_patches_and_says_so() {
    let response =
        to_agent_response(&output(), &request(TrustMode::Task), "opencode").expect("valid output");
    assert_eq!(response.session, "session-7");
    assert!(response.patches.is_empty());
    assert_eq!(
        response.messages,
        vec![
            "done".to_string(),
            super::answer::TASK_PATCHES_DROPPED.to_string()
        ]
    );
}

#[test]
fn checkpoint_flag_is_only_an_advisory_message_in_ask_mode() {
    let response =
        to_agent_response(&output(), &request(TrustMode::Ask), "opencode").expect("valid");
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
    assert!(to_agent_response(&bad, &request(TrustMode::Task), "opencode").is_err());
    assert!(parse_json("not json at all", "fluid").is_err());
    let noisy = parse_json("starting...\n{\"agent\":\"x\"}", "fluid").expect("json line");
    assert_eq!(noisy["agent"], "x");
}

#[test]
fn an_answer_in_the_contract_shape_unwraps_its_messages() {
    let answer = r#"{"agent":"opencode","session":"ses_1","patches":[],"messages":["{\"reply\": \"Two questions?\", \"draft\": null}"],"narrative":null}"#;
    let response = answer_response(answer, &request(TrustMode::Task), &config("unused"));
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
        &request(TrustMode::Task),
        &config("unused"),
    );
    assert_eq!(
        response.messages,
        vec!["Which screen is affected?".to_string()]
    );
    assert!(response.patches.is_empty());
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
    let response = answer_response(answer, &request(TrustMode::Task), &config("unused"));
    assert_eq!(response.messages, ["Added bye", "cargo test: PASS"]);
    assert_eq!(response.narrative.as_deref(), Some("Done."));
}

#[test]
fn an_answer_object_after_narration_on_the_same_line_parses() {
    let answer = r#"I'll commit the change now.{"agent":"opencode","messages":[{"kind":"delivery","text":"Pushed"}],"patches":[]}"#;
    let value = parse_json(answer, "fluid").expect("trailing object");
    assert_eq!(value["messages"][0]["text"], "Pushed");
    let response = answer_response(answer, &request(TrustMode::Task), &config("unused"));
    assert_eq!(response.messages, ["Pushed"]);
}

#[test]
fn a_message_without_text_is_an_error_not_a_raw_envelope() {
    let value = serde_json::json!({ "messages": [{ "kind": "check" }] });
    assert!(to_agent_response(&value, &request(TrustMode::Task), "opencode").is_err());
}

#[test]
fn a_single_string_message_is_the_answer() {
    let answer = "{\"agent\": \"fluid\", \"patches\": [], \"messages\": \"Apple and Banana.\"}";
    let response = answer_response(answer, &request(TrustMode::Task), &config("unused"));
    assert_eq!(response.messages, ["Apple and Banana."]);
}

/// Recorded from claude-agent-acp 0.113.0 (`fixtures/acp/claude-agent-acp-0.113.0-mcp-delegate.jsonl`):
/// the contract object in a ```json fence, then a sentence after the closing fence.
#[test]
fn a_fenced_answer_followed_by_prose_unwraps_its_messages() {
    let mut text = String::new();
    for line in
        include_str!("../../../fixtures/acp/claude-agent-acp-0.113.0-mcp-delegate.jsonl").lines()
    {
        let line: Value = serde_json::from_str(line).expect("recorded line");
        let update = &line["msg"]["params"]["update"];
        if update["sessionUpdate"] == "agent_message_chunk" {
            text.push_str(update["content"]["text"].as_str().expect("text"));
        }
    }
    assert!(text.starts_with("```json") && !text.trim_end().ends_with("```"));
    let response = answer_response(&text, &request(TrustMode::Task), &config("x"));
    assert_eq!(response.messages.len(), 2, "{response:?}");
    assert!(response.messages[0].starts_with("Changed nothing."));
    assert!(response.narrative.is_some_and(|text| text.contains("is 3")));
    // A fence that holds no JSON object is still plain text.
    let plain = "```sh\nls\n```\nThen done.";
    assert!(parse_json(plain, "x").is_err());
}
