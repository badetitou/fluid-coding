//! Deterministic agent double for tests and the offline demo. No process, no network, no writes.

use std::{future::Future, pin::Pin};

use fluid_core::{
    AgentPort, AgentRequest, AgentResponse, CURRENT_CONTRACT_VERSION, FilePatch, PatchHunk,
    PatchProposal, PluginError, PluginHost, PluginKind, PluginManifest, PluginRuntime, TrustMode,
};

use super::{FAKE_ID, checkpoint_notice};

/// Demo file path: deliberately never created. The patch is a proposal, not a write.
const DEMO_PATH: &str = "__fluid_fake_agent_demo__.ts";

/// Task key of the Teams assistant: the double answers with the user's last message, verbatim, so
/// tests script both plain replies and JSON proposals. The message `fail` makes the run fail.
pub(crate) const SCRIPTED_TASK: &str = "teams-assistant";

fn scripted(request: &AgentRequest) -> Result<AgentResponse, PluginError> {
    let line = request
        .prompt
        .lines()
        .rev()
        .find_map(|line| line.strip_prefix("User: "))
        .unwrap_or_default()
        .trim();
    if line == "fail" {
        return Err(PluginError::new(FAKE_ID, "scripted failure"));
    }
    Ok(AgentResponse {
        agent: FAKE_ID.into(),
        session: "fake-session-scripted".into(),
        patches: Vec::new(),
        messages: vec![line.to_string()],
        narrative: None,
    })
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct FakeAgent;

impl AgentPort for FakeAgent {
    fn manifest(&self) -> PluginManifest {
        PluginManifest {
            id: FAKE_ID.into(),
            label: "Fake agent (offline)".into(),
            kind: PluginKind::Agent,
            version: "0.1.0".into(),
            capabilities: vec!["run".into(), "patch".into(), "offline".into()],
            config: None,
            runtime: PluginRuntime::Native,
            host: PluginHost::Server,
            entry: String::new(),
            permissions: Vec::new(),
            slots: Vec::new(),
            contract_version: CURRENT_CONTRACT_VERSION,
            inspect: None,
        }
    }

    fn run<'a>(
        &'a self,
        request: &'a AgentRequest,
    ) -> Pin<Box<dyn Future<Output = Result<AgentResponse, PluginError>> + Send + 'a>> {
        Box::pin(async move {
            if request.task_key.trim().is_empty() {
                return Err(PluginError::new(FAKE_ID, "taskKey must not be empty"));
            }
            if request.task_key == SCRIPTED_TASK {
                return scripted(request);
            }
            if request.trust == TrustMode::Task {
                // Task mode shapes issues and never proposes code (ADR-0058).
                return Ok(AgentResponse {
                    agent: FAKE_ID.into(),
                    session: format!("fake-session-{}", request.task_key),
                    patches: Vec::new(),
                    messages: vec![format!("Task noted: {}", request.prompt.trim())],
                    narrative: None,
                });
            }
            let hunk = PatchHunk {
                old_start: 1,
                old_lines: vec!["// replace me".into()],
                new_lines: vec![format!("// {}", request.prompt.trim())],
            };
            let proposal = PatchProposal {
                id: format!("fake-patch-{}", request.task_key),
                task_key: request.task_key.clone(),
                files: vec![FilePatch {
                    path: DEMO_PATH.into(),
                    hunks: vec![hunk],
                    after: None,
                    repo: None,
                }],
                summary: "Deterministic demo patch".into(),
                base_checkpoint: None,
            };
            let messages = vec![
                "Review the proposed hunk before applying.".to_string(),
                checkpoint_notice(),
            ];
            Ok(AgentResponse {
                agent: FAKE_ID.into(),
                session: format!("fake-session-{}", request.task_key),
                patches: vec![proposal],
                messages,
                narrative: None,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(trust: TrustMode) -> AgentRequest {
        AgentRequest {
            model: None,
            attachments: Vec::new(),
            conversation_id: None,
            task_key: "local:12".into(),
            prompt: "make the demo hunk".into(),
            trust,
            files: vec![DEMO_PATH.into()],
            brief: None,
        }
    }

    #[test]
    fn manifest_declares_a_native_in_process_plugin_with_no_permissions() {
        let manifest = FakeAgent.manifest();
        manifest.validate().expect("valid manifest");
        assert_eq!(manifest.runtime, PluginRuntime::Native);
        assert_eq!(manifest.host, PluginHost::Server);
        assert_eq!(manifest.entry, "");
        assert!(manifest.permissions.is_empty());
        assert!(manifest.slots.is_empty());
        assert_eq!(manifest.contract_version, CURRENT_CONTRACT_VERSION);
    }

    #[tokio::test]
    async fn task_mode_answers_without_a_patch() {
        let response = FakeAgent
            .run(&request(TrustMode::Task))
            .await
            .expect("fake agent succeeds");
        assert_eq!(response.agent, FAKE_ID);
        assert!(response.patches.is_empty());
        assert!(response.messages.iter().all(|m| !m.contains("checkpoint")));
        assert!(!std::path::Path::new(DEMO_PATH).exists());
    }

    #[tokio::test]
    async fn ask_and_auto_return_one_hunk_and_a_checkpoint_message_without_writes() {
        for trust in [TrustMode::Ask, TrustMode::Auto] {
            let response = FakeAgent
                .run(&request(trust))
                .await
                .expect("fake agent succeeds");
            assert_eq!(response.patches.len(), 1);
            assert_eq!(response.patches[0].files[0].hunks.len(), 1);
            assert!(response.messages.contains(&checkpoint_notice()));
            assert!(response.patches[0].base_checkpoint.is_none());
            assert!(!std::path::Path::new(DEMO_PATH).exists());
        }
    }

    #[tokio::test]
    async fn rejects_an_empty_task_key() {
        let mut request = request(TrustMode::Task);
        request.task_key = " ".into();
        let error = FakeAgent
            .run(&request)
            .await
            .expect_err("blank task key is rejected");
        assert_eq!(error.plugin, FAKE_ID);
    }
}
