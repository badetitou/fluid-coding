//! Links a delegation to the lead's own `delegate` tool call (ADR-0054 decision 4).
//!
//! The ACP adapter reports every call the lead starts, with its raw input. A call whose input is
//! `{ member, task }` is kept here. When the bridge forwards the same `{ member, task }`, the
//! delegation claims the oldest unclaimed call with that input and nests under its id. The call and
//! the HTTP request race, so a claim waits briefly before it gives up.

use std::{sync::PoisonError, time::Duration};

use fluid_core::{AgentEvent, ToolActivity, ToolStatus};
use serde_json::Value;

use super::registry::TeamRun;

const POLL: Duration = Duration::from_millis(25);

/// A `delegate`-shaped call the lead started.
pub(crate) struct Observed {
    id: String,
    member: String,
    task: String,
    claimed: bool,
}

fn text<'a>(input: &'a Value, key: &str) -> Option<&'a str> {
    input.get(key).and_then(Value::as_str).map(str::trim)
}

/// `{ member, task }` of a `delegate` call, whichever way the agent shows it. Most agents put the MCP
/// tool's arguments in the raw input. opencode 2.4.2 wraps every MCP tool in an `execute` call whose
/// raw input is `{ "code": "await tools.fluid.delegate({ member: \"..\", task: \"..\" })" }`.
pub(crate) fn delegate_args(input: &Value) -> Option<(String, String)> {
    if let (Some(member), Some(task)) = (text(input, "member"), text(input, "task")) {
        return Some((member.to_string(), task.to_string()));
    }
    let code = input.get("code")?.as_str()?;
    let call = code.find("fluid.delegate(")?;
    let rest = &code[call..];
    Some((field(rest, "member")?, field(rest, "task")?))
}

/// The string literal after `key:` in a JavaScript object literal; the key may be quoted.
fn field(source: &str, key: &str) -> Option<String> {
    let mut from = 0;
    while let Some(found) = source[from..].find(key) {
        let start = from + found;
        from = start + key.len();
        let before = source[..start].chars().next_back();
        if before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.') {
            continue;
        }
        let after = source[from..].trim_start_matches(['"', '\'', '`']);
        let Some(value) = after.trim_start().strip_prefix(':') else {
            continue;
        };
        return literal(value.trim_start()).map(|text| text.trim().to_string());
    }
    None
}

/// The contents of the quoted string at the start of `source`, escapes resolved.
fn literal(source: &str) -> Option<String> {
    let mut chars = source.chars();
    let quote = chars.next().filter(|c| matches!(c, '"' | '\'' | '`'))?;
    let mut out = String::new();
    while let Some(c) = chars.next() {
        match c {
            c if c == quote => return Some(out),
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'r' => out.push('\r'),
                'u' => {
                    let hex: String = chars.by_ref().take(4).collect();
                    out.push(
                        u32::from_str_radix(&hex, 16)
                            .ok()
                            .and_then(char::from_u32)?,
                    );
                }
                other => out.push(other),
            },
            c => out.push(c),
        }
    }
    None
}

impl TeamRun {
    /// Called by the ACP adapter for each call the lead starts, with the call's raw input.
    pub(crate) fn observe_call(&self, id: &str, input: &Value) {
        let Some((member, task)) = delegate_args(input) else {
            return;
        };
        let mut calls = self.calls.lock().unwrap_or_else(PoisonError::into_inner);
        // The adapter may repeat a call's input in later updates: one call is observed once.
        if calls.iter().any(|call| call.id == id) {
            return;
        }
        calls.push(Observed {
            id: id.to_string(),
            member,
            task,
            claimed: false,
        });
    }

    fn try_claim(&self, member: &str, task: &str) -> Option<String> {
        let mut calls = self.calls.lock().unwrap_or_else(PoisonError::into_inner);
        let call = calls
            .iter_mut()
            .find(|call| !call.claimed && call.member == member && call.task == task)?;
        call.claimed = true;
        Some(call.id.clone())
    }

    /// The id of the lead's tool call for this delegation, once the lead has reported it.
    pub(super) async fn claim_parent(&self, member: &str, task: &str) -> Option<String> {
        let (member, task) = (member.trim(), task.trim());
        let mut waited = Duration::ZERO;
        loop {
            if let Some(id) = self.try_claim(member, task) {
                return Some(id);
            }
            if waited >= self.claim_wait {
                return None;
            }
            tokio::time::sleep(POLL).await;
            waited += POLL;
        }
    }

    /// A parent for a delegation no tool call could be matched to: `delegate:<n>`, announced to the
    /// lead's progress so the member's events still have a place (nothing is dropped).
    pub(super) fn synthetic_parent(&self, member: &str, task: &str) -> String {
        let number = self
            .synthetic
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst)
            + 1;
        let id = format!("delegate:{number}");
        if let Some(progress) = &self.progress {
            progress.emit(AgentEvent::ToolStarted(ToolActivity {
                id: id.clone(),
                name: fluid_core::DELEGATE_TOOL.into(),
                summary: ToolActivity::preview(&format!("{member}: {task}")),
                status: ToolStatus::Running,
                output: None,
                run: None,
                position: 0,
                question: None,
            }));
        }
        id
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn plain_arguments_are_read_directly() {
        let input = json!({ "member": " reviewer ", "task": "count" });
        assert_eq!(
            delegate_args(&input),
            Some(("reviewer".into(), "count".into()))
        );
        assert_eq!(delegate_args(&json!({ "command": "ls" })), None);
    }

    #[test]
    fn opencodes_execute_wrapper_is_unwrapped_to_the_same_arguments() {
        let code = "const answer = await tools.fluid.delegate({\n  member: \"reviewer\",\n  task: \"Say \\\"hi\\\"\\nthen stop\"\n});\nreturn answer;";
        assert_eq!(
            delegate_args(&json!({ "code": code })),
            Some(("reviewer".into(), "Say \"hi\"\nthen stop".into()))
        );
        let other = "await tools.github.search({ member: \"x\", task: \"y\" })";
        assert_eq!(delegate_args(&json!({ "code": other })), None);
    }
}
