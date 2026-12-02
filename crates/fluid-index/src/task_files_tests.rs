use super::*;
use crate::load_local_tasks;
use serde_json::json;
use std::{
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static SEQ: AtomicU64 = AtomicU64::new(0);

fn temp_project() -> (Project, PathBuf) {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let root = std::env::temp_dir().join(format!(
        "fluid-task-files-{nanos}-{}-{}",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&root).expect("root");
    let project: Project = serde_json::from_value(json!({
        "id": "t", "name": "T", "workspaceRoot": root.to_string_lossy(),
        "repos": [{ "key": "app", "path": "." }], "activeRepo": "app",
    }))
    .expect("project");
    (project, root)
}

const PARKED: &str =
    "---\nid: 1\ntitle: Parked work\nstatus: parked\ncreated: 2026-11-25\nowner: me\n---\nBody\n";

#[test]
fn first_creation_makes_the_directory_and_the_file() {
    let (project, root) = temp_project();
    let task = create_local_task(&project, |n| {
        Task::local(n, "Probe persistence", "2026-11-26T00:00:00Z")
    })
    .expect("create");
    assert_eq!(task.key, "local:1");
    let text =
        fs::read_to_string(root.join(".claude/issues/1-probe-persistence.md")).expect("file");
    assert!(text.contains("title: Probe persistence"));
    let (tasks, warnings) = load_local_tasks(&project);
    assert_eq!(tasks.len(), 1);
    assert!(warnings.is_empty());
    fs::remove_dir_all(root).ok();
}

#[test]
fn numbering_follows_the_disk_including_unparsable_files() {
    let (project, root) = temp_project();
    let dir = root.join(".claude/issues");
    fs::create_dir_all(&dir).expect("dir");
    fs::write(dir.join("1-parked.md"), PARKED).expect("write");
    fs::write(dir.join("7-broken.md"), "no frontmatter here").expect("write");
    fs::write(dir.join("notes.md"), "---\nid: 9\n---\n").expect("write");
    assert_eq!(next_local_number(&project).expect("next"), 10);
    let task = create_local_task(&project, |n| {
        Task::local(n, "After", "2026-11-26T00:00:00Z")
    })
    .expect("create");
    assert_eq!(task.number, Some(10));
    fs::remove_dir_all(root).ok();
}

#[test]
fn saving_keeps_the_status_token_and_unknown_keys_and_leaves_no_temp_file() {
    let (project, root) = temp_project();
    let dir = root.join(".claude/issues");
    fs::create_dir_all(&dir).expect("dir");
    fs::write(dir.join("1-parked.md"), PARKED).expect("write");
    let (_, warnings) = load_local_tasks(&project);
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].message.contains("parked"));
    assert_eq!(warnings[0].path, ".claude/issues/1-parked.md");
    update_local_task(&project, 1, |task| task.title = "Renamed".into()).expect("save");
    let text = fs::read_to_string(dir.join("1-parked.md")).expect("file");
    assert!(text.contains("status: parked") && text.contains("owner: me"));
    assert!(text.contains("title: Renamed"));
    let names = fs::read_dir(&dir).expect("dir").flatten().count();
    assert_eq!(names, 1, "no temp file left behind");
    fs::remove_dir_all(root).ok();
}

#[test]
fn a_write_failure_is_a_typed_error() {
    let (project, root) = temp_project();
    fs::create_dir_all(root.join(".claude")).expect("dir");
    fs::write(
        root.join(".claude/issues"),
        "a file where the directory should be",
    )
    .expect("block");
    let error = create_local_task(&project, |n| Task::local(n, "X", "2026-11-26T00:00:00Z"));
    assert!(
        matches!(
            error,
            Err(TaskWriteError::Read { .. } | TaskWriteError::Write { .. })
        ),
        "{error:?}"
    );
    fs::remove_dir_all(root).ok();
}

#[test]
fn update_applies_to_what_is_on_disk_now_and_never_creates_files() {
    let (project, root) = temp_project();
    let dir = root.join(".claude/issues");
    fs::create_dir_all(&dir).expect("dir");
    fs::write(dir.join("1-parked.md"), PARKED).expect("write");
    let edited = PARKED.replace("Body", "Edited externally");
    fs::write(dir.join("1-parked.md"), edited).expect("external edit");
    let task = update_local_task(&project, 1, |task| task.title = "New".into()).expect("update");
    assert!(task.body.contains("Edited externally"));
    let text = fs::read_to_string(dir.join("1-parked.md")).expect("file");
    assert!(text.contains("Edited externally") && text.contains("title: New"));
    let missing = update_local_task(&project, 5, |_| {});
    assert!(
        matches!(missing, Err(TaskWriteError::NotFound(_))),
        "{missing:?}"
    );
    assert_eq!(fs::read_dir(&dir).expect("dir").flatten().count(), 1);
    fs::remove_dir_all(root).ok();
}

#[test]
fn a_failed_rename_is_a_typed_error_and_removes_the_temp_file() {
    let (_, root) = temp_project();
    let target = root.join("issues/1-x.md");
    fs::create_dir_all(target.join("occupied")).expect("target is a non-empty directory");
    let error = atomic_write(&target, "text");
    assert!(
        matches!(error, Err(TaskWriteError::Write { .. })),
        "{error:?}"
    );
    let leftovers = fs::read_dir(root.join("issues"))
        .expect("dir")
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
        .count();
    assert_eq!(leftovers, 0);
    fs::remove_dir_all(root).ok();
}

#[test]
fn the_next_number_overflow_is_a_typed_error() {
    let (project, root) = temp_project();
    let dir = root.join(".claude/issues");
    fs::create_dir_all(&dir).expect("dir");
    fs::write(dir.join(format!("{}-max.md", u64::MAX)), "x").expect("write");
    assert!(matches!(
        next_local_number(&project),
        Err(TaskWriteError::NumberOverflow)
    ));
    fs::remove_dir_all(root).ok();
}

#[test]
fn warnings_carry_the_repo_path_for_non_root_repos() {
    let (_, root) = temp_project();
    let project: Project = serde_json::from_value(json!({
        "id": "t", "name": "T", "workspaceRoot": root.to_string_lossy(),
        "repos": [{ "key": "api", "path": "services/api" }], "activeRepo": "api",
    }))
    .expect("project");
    let dir = root.join("services/api/.claude/issues");
    fs::create_dir_all(&dir).expect("dir");
    fs::write(dir.join("2-bad.md"), "nothing").expect("write");
    let (_, warnings) = load_local_tasks(&project);
    assert_eq!(warnings[0].path, "services/api/.claude/issues/2-bad.md");
    assert!(
        warnings[0]
            .message
            .contains("services/api/.claude/issues/2-bad.md")
    );
    fs::remove_dir_all(root).ok();
}

#[test]
fn a_chat_task_is_kept_in_fluid_tasks_when_local_tasks_are_off() {
    let (mut project, root) = temp_project();
    project.settings.task_providers = vec!["github".into()];
    let refused = create_local_task(&project, |n| {
        Task::local(n, "Local", "2026-11-26T00:00:00Z")
    });
    assert!(matches!(refused, Err(TaskWriteError::Disabled)));

    let task = create_chat_task(&project, |n| {
        Task::local(n, "Chat work", "2026-11-26T00:00:00Z")
    })
    .expect("chat task");
    assert_eq!(task.key, "local:1");
    assert!(root.join(".fluid/tasks/1-chat-work.md").is_file());
    assert!(!root.join(".claude").exists());

    let (tasks, warnings) = load_local_tasks(&project);
    assert_eq!(
        tasks.iter().map(|t| t.key.as_str()).collect::<Vec<_>>(),
        ["local:1"]
    );
    assert!(warnings.is_empty());

    let updated =
        update_local_task(&project, 1, |task| task.title = "Renamed".into()).expect("update");
    assert_eq!(updated.title, "Renamed");
    fs::remove_dir_all(root).ok();
}

#[test]
fn chat_tasks_and_local_issues_share_one_number_sequence() {
    let (project, root) = temp_project();
    create_chat_task(&project, |n| Task::local(n, "Chat", "2026-11-26T00:00:00Z")).expect("chat");
    let issue = create_local_task(&project, |n| {
        Task::local(n, "Issue", "2026-11-26T00:00:00Z")
    })
    .expect("issue");
    assert_eq!(issue.key, "local:2");
    fs::remove_dir_all(root).ok();
}
