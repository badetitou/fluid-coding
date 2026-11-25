//! Agent sessions as the shell lists them. A session is recorded from one agent run; anything the
//! run did not report (model name, line counts) stays `None` instead of being guessed.

use serde::Serialize;

use crate::AgentResponse;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SessionStatus {
    Review,
    Applied,
    Watching,
    Idle,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AgentSession {
    pub id: String,
    pub provider: String,
    pub model: Option<String>,
    pub title: String,
    pub status: SessionStatus,
    pub files: usize,
    pub additions: Option<u32>,
    pub deletions: Option<u32>,
    pub note: String,
}

/// Builds the listed session for one run. A run with patches waits for review; otherwise it is idle.
pub fn session_from_run(provider: &str, prompt: &str, response: &AgentResponse) -> AgentSession {
    let mut paths: Vec<&str> = response
        .patches
        .iter()
        .flat_map(|patch| patch.files.iter().map(|file| file.path.as_str()))
        .collect();
    paths.sort_unstable();
    paths.dedup();
    let status = if paths.is_empty() {
        SessionStatus::Idle
    } else {
        SessionStatus::Review
    };
    let note = response
        .narrative
        .clone()
        .or_else(|| response.messages.first().cloned())
        .unwrap_or_default();
    AgentSession {
        id: response.session.clone(),
        provider: provider.to_string(),
        model: None,
        title: prompt.lines().next().unwrap_or_default().trim().to_string(),
        status,
        files: paths.len(),
        additions: None,
        deletions: None,
        note,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FilePatch, PatchProposal};

    fn response(paths: &[&str]) -> AgentResponse {
        AgentResponse {
            agent: "fake".into(),
            session: "s-1".into(),
            patches: vec![PatchProposal {
                id: String::new(),
                task_key: "local:1".into(),
                files: paths
                    .iter()
                    .map(|path| FilePatch {
                        path: (*path).into(),
                        hunks: Vec::new(),
                        after: None,
                        repo: None,
                    })
                    .collect(),
                summary: String::new(),
                base_checkpoint: None,
            }],
            messages: vec!["first message".into()],
            narrative: None,
        }
    }

    #[test]
    fn a_run_with_patches_waits_for_review_and_counts_distinct_files() {
        let session = session_from_run(
            "claude-code",
            "Add tag orphan detection\nmore",
            &response(&["a.rs", "a.rs", "b.rs"]),
        );
        assert_eq!(session.status, SessionStatus::Review);
        assert_eq!(session.files, 2);
        assert_eq!(session.title, "Add tag orphan detection");
        assert_eq!(session.note, "first message");
        assert_eq!(session.additions, None);
    }

    #[test]
    fn a_run_without_patches_is_idle() {
        let session = session_from_run("opencode", "Explain", &response(&[]));
        assert_eq!(session.status, SessionStatus::Idle);
        assert_eq!(session.files, 0);
    }
}
