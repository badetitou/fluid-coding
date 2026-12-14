use super::model::Task;
use super::providers::{branch_name, commit_footer};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AcceptanceItem {
    pub text: String,
    pub done: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaskBrief {
    pub key: String,
    pub short_id: String,
    pub title: String,
    pub status: String,
    pub context: String,
    pub acceptance: Vec<AcceptanceItem>,
    pub out_of_scope: String,
    pub branch: String,
    pub commit_footer: String,
    pub files_to_read: Vec<String>,
    pub commands: Vec<String>,
    pub rules: Vec<String>,
    /// The predecessor's still-open branch this task builds on; absent for a task cut from the default branch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_branch: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaskContext {
    #[serde(default)]
    pub files_to_read: Vec<String>,
    #[serde(default)]
    pub commands: Vec<String>,
    #[serde(default)]
    pub rules: Vec<String>,
    #[serde(default)]
    pub base_branch: Option<String>,
}

/// The 10–20 line brief handed to an implementer. It is generated from the issue body plus the
/// project context in `.claude/team.md`; no model is needed to produce it.
pub fn make_brief(task: &Task, context: &TaskContext) -> TaskBrief {
    TaskBrief {
        key: task.key.clone(),
        short_id: task.short_id(),
        title: task.title.clone(),
        status: task.status.label().to_string(),
        context: section(task.body.as_str(), "Context"),
        acceptance: acceptance(task.body.as_str()),
        out_of_scope: section(task.body.as_str(), "Out of scope"),
        branch: task.branch.clone().unwrap_or_else(|| branch_name(task)),
        commit_footer: commit_footer(task),
        files_to_read: context.files_to_read.clone(),
        commands: context.commands.clone(),
        rules: context.rules.clone(),
        base_branch: context.base_branch.clone(),
    }
}

/// Deterministic agent handoff built from a brief. The agent gets the issue, its acceptance
/// criteria and the project rules, never the whole chat history.
pub fn handoff_prompt(brief: &TaskBrief) -> String {
    let mut lines = vec![
        format!("Implement task {} — {}", brief.key, brief.title),
        format!("Branch: {}", brief.branch),
        format!("Commit footer: {}", brief.commit_footer),
    ];
    if let Some(base) = &brief.base_branch {
        lines.push(format!(
            "Base: this branch builds on `{base}`, the predecessor's still-open branch, never `main`. Start from `{base}` and keep it as the base of your work."
        ));
    }
    if !brief.context.is_empty() {
        lines.push("Context:".to_string());
        lines.push(brief.context.clone());
    }
    lines.push("Acceptance criteria:".to_string());
    if brief.acceptance.is_empty() {
        lines.push("- (none extracted from the issue)".to_string());
    } else {
        for item in &brief.acceptance {
            let mark = if item.done { 'x' } else { ' ' };
            lines.push(format!("- [{mark}] {}", item.text));
        }
    }
    if !brief.out_of_scope.is_empty() {
        lines.push("Out of scope:".to_string());
        lines.push(brief.out_of_scope.clone());
    }
    if !brief.files_to_read.is_empty() {
        lines.push(format!("Read first: {}", brief.files_to_read.join(", ")));
    }
    if !brief.commands.is_empty() {
        lines.push(format!("Check: {}", brief.commands.join(" · ")));
    }
    if !brief.rules.is_empty() {
        lines.push(format!("Rules: {}", brief.rules.join(" · ")));
    }
    lines.push("Work in the task worktree and return reviewable patches.".to_string());
    lines.join("\n")
}

/// The handoff for a task, plus the delivery rule a forge task needs (a draft request).
pub fn handoff_prompt_for(brief: &TaskBrief, task: &Task) -> String {
    let mut prompt = handoff_prompt(brief);
    if let Some(delivery) =
        super::delivery::delivery_instructions_for(task, brief.base_branch.as_deref())
    {
        prompt.push('\n');
        prompt.push_str(&delivery);
    }
    prompt
}

/// The follow-up prompt when a reviewer comments on an in-review task: the handoff again, then the
/// comment, so the agent continues in the same worktree with the brief's checks and commit footer.
pub fn review_comment_prompt(brief: &TaskBrief, task: &Task, comment: &str) -> String {
    let mut prompt = handoff_prompt_for(brief, task);
    prompt.push_str(
        "\n\nReview comment from the user. Address it in this worktree, run the checks above and commit on the task branch:\n",
    );
    prompt.push_str(comment.trim());
    prompt
}

/// The prompt when the reviewer asks for a merge conflict fix on a task branch: the handoff again,
/// then the fix instruction, so the agent merges the base in, resolves the conflicts and commits.
pub fn merge_conflict_prompt(brief: &TaskBrief, task: &Task) -> String {
    let mut prompt = handoff_prompt_for(brief, task);
    prompt.push_str(
        "\n\nFix the merge conflict on this task branch: merge the base branch in, resolve every conflicting file, run the brief checks, and commit the resolution on this branch.",
    );
    prompt
}

pub fn section(body: &str, name: &str) -> String {
    let lines = body.lines().map(str::trim_end).collect::<Vec<_>>();
    let heading = format!("## {}", name.to_ascii_lowercase());
    let start = lines
        .iter()
        .position(|line| line.trim().to_ascii_lowercase() == heading);
    let Some(start) = start else {
        return String::new();
    };
    let mut collected = Vec::new();
    for line in lines.iter().skip(start + 1) {
        if line.trim_start().starts_with("## ") {
            break;
        }
        collected.push(*line);
    }
    while collected.first().is_some_and(|line| line.trim().is_empty()) {
        collected.remove(0);
    }
    while collected.last().is_some_and(|line| line.trim().is_empty()) {
        collected.pop();
    }
    collected.join("\n")
}

pub fn acceptance(body: &str) -> Vec<AcceptanceItem> {
    section(body, "Acceptance criteria")
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            let (done, text) = trimmed
                .strip_prefix("- [x]")
                .map(|text| (true, text))
                .or_else(|| trimmed.strip_prefix("- [ ]").map(|text| (false, text)))?;
            let text = text.trim();
            if text.is_empty() {
                None
            } else {
                Some(AcceptanceItem {
                    text: text.to_string(),
                    done,
                })
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tasks::model::Task;

    #[test]
    fn extracts_sections_and_checkboxes() {
        let mut task = Task::local(12, "Add task tracking", "2026-11-25T10:00:00Z");
        task.body = "## Context\nNeed a board.\n\n## Acceptance criteria\n- [ ] Local issues\n- [x] Rust model\n\n## Out of scope\nHosted sync.\n".into();
        let brief = make_brief(
            &task,
            &TaskContext {
                files_to_read: vec!["crates/fluid-core/src/tasks".into()],
                commands: vec!["cargo test --workspace".into()],
                rules: vec!["one issue, one branch".into()],
                ..TaskContext::default()
            },
        );
        assert_eq!(brief.context, "Need a board.");
        assert_eq!(brief.acceptance.len(), 2);
        assert!(brief.acceptance[1].done);
        assert_eq!(brief.out_of_scope, "Hosted sync.");
        assert_eq!(brief.branch, "12-add-task-tracking");
        assert_eq!(brief.commit_footer, "Refs #12");
    }

    #[test]
    fn missing_sections_are_empty() {
        assert!(section("no headings", "Context").is_empty());
        assert!(acceptance("## Acceptance criteria\n\n").is_empty());
    }

    #[test]
    fn handoff_prompt_carries_the_actionable_brief_only() {
        let mut task = Task::local(12, "Add task tracking", "2026-11-25T10:00:00Z");
        task.body = "## Context\nNeed a board.\n\n## Acceptance criteria\n- [ ] Local issues\n- [x] Rust model\n\n## Out of scope\nHosted sync.\n".into();
        let brief = make_brief(
            &task,
            &TaskContext {
                files_to_read: vec!["crates/fluid-core/src/tasks".into()],
                commands: vec!["cargo test --workspace".into()],
                rules: vec!["one issue, one branch".into()],
                ..TaskContext::default()
            },
        );
        let prompt = handoff_prompt(&brief);
        assert!(prompt.contains("Implement task local:12 — Add task tracking"));
        assert!(prompt.contains("Branch: 12-add-task-tracking"));
        assert!(prompt.contains("Refs #12"));
        assert!(prompt.contains("Need a board."));
        assert!(prompt.contains("- [ ] Local issues"));
        assert!(prompt.contains("- [x] Rust model"));
        assert!(prompt.contains("Hosted sync."));
        assert!(prompt.contains("Read first: crates/fluid-core/src/tasks"));
        assert!(prompt.contains("Check: cargo test --workspace"));
        assert!(prompt.contains("Rules: one issue, one branch"));
    }

    #[test]
    fn a_base_branch_is_named_only_when_given() {
        let task = Task::local(12, "Add task tracking", "2026-11-25T10:00:00Z");
        let plain = handoff_prompt(&make_brief(&task, &TaskContext::default()));
        assert!(!plain.contains("Base:"));
        let context = TaskContext {
            base_branch: Some("11-first".into()),
            ..TaskContext::default()
        };
        let based = handoff_prompt(&make_brief(&task, &context));
        assert!(
            based.contains(
                "builds on `11-first`, the predecessor's still-open branch, never `main`"
            )
        );
        assert_eq!(based.replacen(based.lines().nth(2).map_or("", |_| "Base: this branch builds on `11-first`, the predecessor's still-open branch, never `main`. Start from `11-first` and keep it as the base of your work.\n"), "", 1), plain);
    }

    #[test]
    fn a_review_comment_follows_the_handoff_in_the_same_worktree() {
        let task = Task::local(12, "Add task tracking", "2026-11-25T10:00:00Z");
        let brief = make_brief(&task, &TaskContext::default());
        let prompt = review_comment_prompt(&brief, &task, "  Rename the helper.  ");
        assert!(prompt.starts_with(&handoff_prompt_for(&brief, &task)));
        assert!(prompt.contains("Review comment from the user"));
        assert!(prompt.ends_with("Rename the helper."));
    }

    #[test]
    fn a_merge_conflict_fix_follows_the_handoff_and_names_the_conflict() {
        let task = Task::local(12, "Add task tracking", "2026-11-25T10:00:00Z");
        let brief = make_brief(&task, &TaskContext::default());
        let prompt = merge_conflict_prompt(&brief, &task);
        assert!(prompt.starts_with(&handoff_prompt_for(&brief, &task)));
        assert!(prompt.contains("Fix the merge conflict on this task branch"));
    }

    #[test]
    fn a_forge_task_is_asked_for_a_draft_request_and_a_local_one_is_not() {
        use super::super::model::TaskSource;
        let task = Task::local(12, "Add task tracking", "2026-11-25T10:00:00Z");
        let brief = make_brief(&task, &TaskContext::default());
        assert!(!handoff_prompt_for(&brief, &task).contains("draft"));

        let mut remote = task.clone();
        remote.source = TaskSource::Github;
        remote.number = Some(31);
        let prompt = handoff_prompt_for(&brief, &remote);
        assert!(prompt.contains("open a draft pull request"));
        assert!(prompt.contains("Closes #31"));
        assert!(prompt.contains("commit each step on the task branch and push after each commit"));
        assert!(prompt.contains("mark the request ready for review"));
        assert!(!prompt.contains("Do not mark it ready"));
    }
}
