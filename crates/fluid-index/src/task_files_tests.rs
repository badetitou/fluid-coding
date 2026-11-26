use super::*;
use crate::load_local_tasks;
use serde_json::json;
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_project() -> (Project, PathBuf) {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let root =
        std::env::temp_dir().join(format!("fluid-task-files-{nanos}-{}", std::process::id()));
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
    let (tasks, warnings) = load_local_tasks(&project);
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].message.contains("parked"));
    assert_eq!(warnings[0].path, ".claude/issues/1-parked.md");
    let mut task = tasks[0].clone();
    task.title = "Renamed".into();
    save_local_task(&project, &task).expect("save");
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
