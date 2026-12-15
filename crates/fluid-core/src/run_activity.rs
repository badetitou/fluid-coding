//! What the last agent run of a conversation did, as a Board card shows it (#330): tool-call counters
//! and the last few steps. Pure: derived from the stored turn, so a list never loads a whole
//! conversation. Sub-agent calls are not counted; the card shows the conversation's own calls.

use serde::{Deserialize, Serialize};

use crate::{ChatTurn, ToolActivity};

/// How many steps a card's timeline carries.
pub const STEP_LIMIT: usize = 5;

/// Tool calls of the last run. `searches` are reads, searches and fetches; `edits` are file changes.
/// A call that is neither (a shell command, think, a question, an unknown tool) only counts in
/// `total`: a `cat` or `git status` is not an edit.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ToolCounts {
    pub total: usize,
    pub searches: usize,
    pub edits: usize,
}

/// `search`: reads and looks things up. `edit`: changes files. `other`: the rest, shell included.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum StepKind {
    Search,
    Edit,
    #[default]
    Other,
}

/// One tool call of the timeline: what it was (`label`), when it started and its kind.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RunStep {
    pub label: String,
    /// RFC 3339. The turn's start for a call stored before calls were stamped.
    pub at: String,
    pub kind: StepKind,
}

/// Sorts a tool by its name, the ACP kind ("read", "edit", "shell") or a CLI's own ("Grep", "Bash").
pub fn step_kind(name: &str) -> StepKind {
    match name.to_ascii_lowercase().as_str() {
        "read" | "search" | "fetch" | "grep" | "glob" | "ls" | "list" | "webfetch"
        | "websearch" | "web_search" | "web_fetch" => StepKind::Search,
        "edit" | "write" | "multiedit" | "notebookedit" | "delete" | "move" | "patch"
        | "apply_patch" => StepKind::Edit,
        _ => StepKind::Other,
    }
}

pub fn tool_counts(tools: &[ToolActivity]) -> ToolCounts {
    let mut counts = ToolCounts {
        total: tools.len(),
        ..ToolCounts::default()
    };
    for tool in tools {
        match step_kind(&tool.name) {
            StepKind::Search => counts.searches += 1,
            StepKind::Edit => counts.edits += 1,
            StepKind::Other => {}
        }
    }
    counts
}

/// The last `STEP_LIMIT` calls of the turn, newest last.
pub fn run_steps(turn: &ChatTurn) -> Vec<RunStep> {
    let skipped = turn.tools.len().saturating_sub(STEP_LIMIT);
    turn.tools
        .iter()
        .skip(skipped)
        .map(|tool| RunStep {
            label: step_label(tool),
            at: tool.at.clone().unwrap_or_else(|| turn.created_at.clone()),
            kind: step_kind(&tool.name),
        })
        .collect()
}

/// The call's name and what it touched, e.g. `read src/main.rs`; the name alone without a summary.
/// A path keeps its last two segments, so an absolute worktree path never hides the file; a command
/// shows its first line.
fn step_label(tool: &ToolActivity) -> String {
    let summary = tool.summary.lines().next().unwrap_or_default().trim();
    if summary.is_empty() {
        return tool.name.clone();
    }
    let shown = if is_path(summary) {
        short_path(summary)
    } else {
        summary.chars().take(80).collect()
    };
    format!("{} {shown}", tool.name)
}

fn is_path(text: &str) -> bool {
    text.contains('/') && !text.contains(char::is_whitespace)
}

/// The last two segments of a path: `/a/b/work/crates/x/main.rs` becomes `x/main.rs`.
fn short_path(path: &str) -> String {
    let segments: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    segments[segments.len().saturating_sub(2)..].join("/")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ToolStatus;

    fn tool(name: &str, summary: &str, at: Option<&str>) -> ToolActivity {
        ToolActivity {
            id: format!("{name}-{summary}"),
            name: name.into(),
            summary: summary.into(),
            status: ToolStatus::Done,
            output: None,
            run: None,
            position: 0,
            question: None,
            at: at.map(Into::into),
            ended_at: None,
        }
    }

    fn turn(tools: Vec<ToolActivity>) -> ChatTurn {
        ChatTurn {
            prompt: String::new(),
            agent_session: String::new(),
            messages: Vec::new(),
            patches: Vec::new(),
            narrative: None,
            created_at: "2026-12-01T10:00:00Z".into(),
            pending: true,
            tools,
            attachments: Vec::new(),
            context: None,
            model: None,
            usage: None,
            started_at: None,
            ended_at: None,
            cost: None,
        }
    }

    #[test]
    fn counts_split_searches_edits_and_the_rest() {
        let tools = vec![
            tool("read", "a.rs", None),
            tool("Grep", "x", None),
            tool("edit", "a.rs", None),
            tool("Bash", "cargo test", None),
            tool("think", "", None),
        ];
        let counts = tool_counts(&tools);
        assert_eq!((counts.total, counts.searches, counts.edits), (5, 2, 1));
    }

    #[test]
    fn a_shell_command_is_not_an_edit() {
        assert_eq!(step_kind("Bash"), StepKind::Other);
        assert_eq!(step_kind("shell"), StepKind::Other);
        assert_eq!(step_kind("write"), StepKind::Edit);
    }

    #[test]
    fn labels_show_the_end_of_a_path_and_the_start_of_a_command() {
        let path = "/Users/me/work/.fluid-coding/worktrees/330-x/crates/fluid-core/src/lib.rs";
        let steps = run_steps(&turn(vec![
            tool("edit", path, None),
            tool("Bash", "git status\nmore", None),
            tool("Grep", "fn main", None),
        ]));
        assert_eq!(steps[0].label, "edit src/lib.rs");
        assert_eq!(steps[1].label, "Bash git status");
        assert_eq!(steps[2].label, "Grep fn main");
    }

    #[test]
    fn steps_keep_the_last_five_newest_last_and_fall_back_to_the_turn_start() {
        let tools: Vec<_> = (0..7)
            .map(|n| {
                tool(
                    "read",
                    &format!("f{n}"),
                    (n > 4).then_some("2026-12-01T10:05:00Z"),
                )
            })
            .collect();
        let steps = run_steps(&turn(tools));
        assert_eq!(steps.len(), STEP_LIMIT);
        assert_eq!(steps[0].label, "read f2");
        assert_eq!(steps[0].at, "2026-12-01T10:00:00Z");
        assert_eq!(steps[4].label, "read f6");
        assert_eq!(steps[4].at, "2026-12-01T10:05:00Z");
        assert_eq!(steps[4].kind, StepKind::Search);
    }

    #[test]
    fn a_blank_summary_labels_the_step_with_the_name() {
        let steps = run_steps(&turn(vec![tool("think", "  ", None)]));
        assert_eq!(steps[0].label, "think");
        assert_eq!(steps[0].kind, StepKind::Other);
    }
}
