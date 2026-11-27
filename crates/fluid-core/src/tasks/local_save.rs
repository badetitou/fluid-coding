//! Saving a local issue without losing what the board does not model: unknown frontmatter keys and
//! the original status token (ADR-0032 rule 3). Pure text in, text out; the caller owns the I/O.

use super::local::serialize_local_markdown;
use super::model::{Task, TaskStatus};

/// Keys `serialize_local_markdown` always writes; every other frontmatter line is preserved.
const KNOWN_KEYS: &[&str] = &[
    "id",
    "title",
    "status",
    "parent",
    "branch",
    "remote",
    "autowork",
    "created",
    "updated",
    "labels",
    "assignees",
    "milestone",
    "remote_key",
    "symbols",
    "cells",
    "changes",
    "pull_requests",
];

/// Serialize `task`, merging in what `existing` (the file currently on disk) carries beyond the
/// board fields: unknown keys keep their original order, and the original `status:` line is kept
/// while the task status still reads the same (an unknown token such as `parked` loads as `todo`,
/// so it survives any save that does not move the task).
pub fn serialize_local_preserving(task: &Task, existing: Option<&str>) -> String {
    let fresh = serialize_local_markdown(task);
    let Some(existing) = existing else {
        return fresh;
    };
    let Some(old_head) = frontmatter_lines(existing) else {
        return fresh;
    };
    let mut lines = fresh.lines().map(str::to_string).collect::<Vec<_>>();
    let Some(close) = lines.iter().skip(1).position(|line| line == "---") else {
        return fresh;
    };
    let close = close + 1;
    if let Some(line) = old_head.iter().find(|line| key_of(line) == Some("status")) {
        let token = line.split_once(':').map_or("", |(_, value)| value.trim());
        if TaskStatus::parse(token).unwrap_or(TaskStatus::Todo) == task.status {
            if let Some(slot) = lines[1..close]
                .iter_mut()
                .find(|line| key_of(line) == Some("status"))
            {
                *slot = line.clone();
            }
        }
    }
    let extras = old_head
        .iter()
        .filter(|line| !line.trim().is_empty())
        .filter(|line| key_of(line).is_none_or(|key| !KNOWN_KEYS.contains(&key)))
        .cloned()
        .collect::<Vec<_>>();
    lines.splice(close..close, extras);
    // `fresh` has no trailing newline guarantee beyond its body; keep it as serialized.
    let mut text = lines.join("\n");
    if fresh.ends_with('\n') {
        text.push('\n');
    }
    text
}

fn frontmatter_lines(text: &str) -> Option<Vec<String>> {
    let rest = text.trim_start().strip_prefix("---\n")?;
    let (head, _) = rest.split_once("\n---")?;
    Some(head.lines().map(str::to_string).collect())
}

fn key_of(line: &str) -> Option<&str> {
    line.split_once(':').map(|(key, _)| key.trim())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tasks::{TaskPatch, parse_local_issue, parse_local_markdown};

    const HAND_WRITTEN: &str = "---\nid: 1\ntitle: Record demos\nstatus: parked\ncreated: 2026-11-25\nupdated: 2026-11-25\nlabels: demo,docs\nowner: claude\nestimate: 3 days\n---\n\n## Context\nBody text.\n";

    #[test]
    fn unknown_status_loads_as_todo_with_a_warning() {
        let issue = parse_local_issue(HAND_WRITTEN).expect("parse");
        assert_eq!(issue.task.status, TaskStatus::Todo);
        assert_eq!(issue.status_token.as_deref(), Some("parked"));
        assert_eq!(issue.warnings.len(), 1);
        assert!(issue.warnings[0].contains("parked"));
    }

    #[test]
    fn save_without_a_status_change_keeps_token_and_unknown_keys() {
        let mut task = parse_local_markdown(HAND_WRITTEN).expect("parse");
        task.title = "Record demo videos".into();
        let text = serialize_local_preserving(&task, Some(HAND_WRITTEN));
        assert!(text.contains("\nstatus: parked\n"), "{text}");
        assert!(
            text.contains("\nowner: claude\nestimate: 3 days\n"),
            "{text}"
        );
        assert!(text.contains("title: Record demo videos"));
        assert!(text.contains("Body text."));
        let again = parse_local_issue(&text).expect("reparse");
        assert_eq!(again.task.title, "Record demo videos");
        assert_eq!(again.status_token.as_deref(), Some("parked"));
    }

    #[test]
    fn moving_the_task_writes_the_canonical_status_and_keeps_extras() {
        let mut task = parse_local_markdown(HAND_WRITTEN).expect("parse");
        task.apply(
            &TaskPatch {
                status: Some(TaskStatus::InReview),
                ..TaskPatch::default()
            },
            "2026-11-26T00:00:00Z",
        );
        let text = serialize_local_preserving(&task, Some(HAND_WRITTEN));
        assert!(text.contains("\nstatus: in-review\n"));
        assert!(!text.contains("parked"));
        assert!(text.contains("owner: claude"));
    }

    #[test]
    fn alias_tokens_survive_an_untouched_status() {
        let text = "---\nid: 2\ntitle: T\nstatus: closed\ncreated: 2026-11-25\n---\nBody\n";
        let task = parse_local_markdown(text).expect("parse");
        assert_eq!(task.status, TaskStatus::Done);
        assert!(serialize_local_preserving(&task, Some(text)).contains("\nstatus: closed\n"));
    }

    #[test]
    fn without_a_file_it_is_the_plain_serialization() {
        let task = Task::local(3, "New", "2026-11-26T00:00:00Z");
        assert_eq!(
            serialize_local_preserving(&task, None),
            serialize_local_markdown(&task)
        );
    }
}
