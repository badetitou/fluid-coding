//! Prompt text and run seed for a configured agent CLI. The instructions follow the resolved
//! access level (ADR-0040) and trust (ADR-0058): `task` runs shape the work and return no patches,
//! `ask`/`auto` outside a worktree propose patches, worktree runs edit in place.

use fluid_core::{AgentRequest, AttachmentRef, TrustMode, prompt_line};

use crate::agents::access::Access;

pub(in crate::agents) fn run_seed(request: &AgentRequest) -> String {
    request
        .conversation_id
        .clone()
        .unwrap_or_else(|| request.task_key.clone())
}

pub(in crate::agents) fn build_prompt(request: &AgentRequest, access: Access) -> String {
    let files = if request.files.is_empty() {
        "files needed for the task".to_string()
    } else {
        request.files.join(", ")
    };
    let brief = request
        .brief
        .as_ref()
        .and_then(|value| serde_json::to_string(value).ok())
        .unwrap_or_else(|| "null".into());
    format!(
        "You are an agent behind fluid-coding's AgentPort.\n{}\n\
         Task key: {}\nFiles: {}\n{}Brief facts: {}\nUser request: {}\n{}",
        mode_line(request.trust, access),
        request.task_key,
        files,
        attachments_section(&request.attachments),
        brief,
        request.prompt,
        answer_contract(request.trust, access),
    )
}

/// Lists the external files the message refers to, each with the status the server decided, so the
/// agent reads the ready ones and says in its reply which ones it could not use (ADR-0049).
fn attachments_section(attachments: &[AttachmentRef]) -> String {
    if attachments.is_empty() {
        return String::new();
    }
    let lines: Vec<String> = attachments.iter().map(prompt_line).collect();
    format!(
        "Attached files (outside the project, referenced by path; not copied):\n{}\n",
        lines.join("\n")
    )
}

fn mode_line(trust: TrustMode, access: Access) -> &'static str {
    match (access, trust) {
        (Access::EditAndRun, _) => {
            "Mode: edit and run. Your current directory is an isolated git worktree for this task. \
             Edit files there directly with your own tools and run the checks listed in the request; \
             fix failures before you answer. When the checks pass, commit on the current branch with \
             the commit footer from the request. Push only the task branch, and only as the request's \
             delivery rule says. Never touch files outside this directory, never push to another branch, \
             never switch or create branches."
        }
        (Access::Edit, _) => {
            "Mode: edit. Your current directory is an isolated git worktree for this task. Edit files \
             there directly with your own tools. Do not run commands that change state, do not commit, \
             never touch files outside this directory."
        }
        (Access::ReadOnly, TrustMode::Task) => {
            "Mode: task. Read the repository with your own read-only tools and help the user shape \
             the work into issues. Do not write files and do not return patches."
        }
        (Access::ReadOnly, TrustMode::Ask) => {
            "Mode: ask (this directory is not a task worktree). Read the repository with your own \
             read-only tools; return patches only and you may request a checkpoint. Do not write files."
        }
        (Access::ReadOnly, TrustMode::Auto) => {
            "Mode: auto. This chat runs in the project directory, not a task worktree, so file writes \
             and commands are disabled for this run. Read the repository with your own read-only tools; \
             return patches only and you may request a checkpoint. Do not write files."
        }
    }
}

fn answer_contract(trust: TrustMode, access: Access) -> &'static str {
    match (access, trust) {
        (Access::ReadOnly, TrustMode::Task) => {
            "Return one JSON object with `agent`, `session`, `messages` (plain strings: your answer to \
             the user) and optional `narrative`. Leave `patches` empty: task mode never proposes code."
        }
        (Access::ReadOnly, TrustMode::Ask | TrustMode::Auto) => {
            "Return one JSON object with `agent`, `session`, `patches`, `messages` (plain strings: your \
             answer to the user) and optional `narrative`.\n\
             Each patch has `id`, `taskKey`, `files` (`path`, `hunks` with `oldStart`, `oldLines`, `newLines`), `summary`.\n\
             You may set `checkpoint: true`; the edit plugin enforces checkpoints. Never write files yourself."
        }
        (Access::Edit | Access::EditAndRun, _) => {
            "When you are done, return one JSON object with `agent`, `session`, `messages` (what you \
             changed, and each check with its result) and optional `narrative`. Leave `patches` empty: \
             your changes are already in the worktree."
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(trust: TrustMode) -> AgentRequest {
        AgentRequest {
            model: None,
            attachments: Vec::new(),
            team: None,
            conversation_id: None,
            task_key: "local:1".into(),
            prompt: "Implement task local:1".into(),
            trust,
            files: Vec::new(),
            brief: None,
        }
    }

    #[test]
    fn no_prompt_points_at_mcp_tools_that_are_not_passed() {
        for access in [Access::ReadOnly, Access::Edit, Access::EditAndRun] {
            let prompt = build_prompt(&request(TrustMode::Auto), access);
            assert!(!prompt.contains("MCP"), "{prompt}");
        }
    }

    #[test]
    fn task_runs_are_read_only_and_never_ask_for_patches() {
        let prompt = build_prompt(&request(TrustMode::Task), Access::ReadOnly);
        assert!(prompt.contains("Mode: task"), "{prompt}");
        assert!(prompt.contains("do not return patches"));
        assert!(!prompt.contains("return patches only"));
        assert!(!prompt.contains("`oldStart`"));
    }

    #[test]
    fn ask_outside_a_worktree_keeps_the_patch_contract() {
        let prompt = build_prompt(&request(TrustMode::Ask), Access::ReadOnly);
        assert!(prompt.contains("return patches only"));
        assert!(prompt.contains("Never write files yourself"));
        assert!(prompt.contains("`oldStart`"));
    }

    #[test]
    fn worktree_runs_edit_in_place_and_run_the_checks() {
        let prompt = build_prompt(&request(TrustMode::Auto), Access::EditAndRun);
        assert!(prompt.contains("isolated git worktree"));
        assert!(prompt.contains("run the checks"));
        assert!(prompt.contains("Push only the task branch"));
        assert!(prompt.contains("never push to another branch"));
        assert!(!prompt.contains("Never write files"));
        let edit = build_prompt(&request(TrustMode::Ask), Access::Edit);
        assert!(edit.contains("Edit files"));
        assert!(edit.contains("do not commit"));
    }

    #[test]
    fn attached_files_are_listed_with_their_status() {
        let mut request = request(TrustMode::Task);
        request.attachments = vec![AttachmentRef {
            id: "a1".into(),
            name: "clip.mp4".into(),
            absolute_path: "/Users/me/clip.mp4".into(),
            media_type: "video/mp4".into(),
            size_bytes: None,
            modified_at: None,
            status: Some(fluid_core::AttachmentStatus::Unsupported),
        }];
        let prompt = build_prompt(&request, Access::ReadOnly);
        assert!(prompt.contains("Attached files"), "{prompt}");
        assert!(prompt.contains("/Users/me/clip.mp4"));
        assert!(prompt.contains("not supported; say so in your reply"));
        assert!(
            !build_prompt(&self::request(TrustMode::Task), Access::ReadOnly)
                .contains("Attached files")
        );
    }

    #[test]
    fn auto_outside_a_worktree_says_it_is_auto_and_stays_read_only() {
        let prompt = build_prompt(&request(TrustMode::Auto), Access::ReadOnly);
        assert!(prompt.contains("Mode: auto."), "{prompt}");
        assert!(!prompt.contains("Mode: ask"), "{prompt}");
        assert!(prompt.contains("not a task worktree"));
        assert!(prompt.contains("Do not write files"));
    }

    #[test]
    fn ask_outside_a_worktree_falls_back_to_proposals() {
        let prompt = build_prompt(&request(TrustMode::Ask), Access::ReadOnly);
        assert!(prompt.contains("not a task worktree"));
        assert!(prompt.contains("Do not write files"));
    }
}
