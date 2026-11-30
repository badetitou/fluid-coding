use super::*;
use crate::routes::tasks::tests::start_work_workspace;
use std::fs;

fn chat_request(task_key: &str, trust: TrustMode) -> AgentRequest {
    AgentRequest {
        model: None,
        attachments: Vec::new(),
        team: None,
        conversation_id: None,
        task_key: task_key.into(),
        prompt: "Continue".into(),
        trust,
        files: Vec::new(),
        brief: None,
    }
}

#[tokio::test]
async fn a_chat_message_creates_the_task_worktree_unless_it_is_propose() {
    let path = start_work_workspace();
    let state = AppState::try_new_in(path.clone()).expect("state");

    // Propose never creates a worktree: the task stays read-only in the project.
    let proposed = chat_workdir(&state, &chat_request("local:1", TrustMode::Propose))
        .await
        .expect("workdir");
    assert!(matches!(proposed, Some(agents::Workdir::Project(_))));

    // The first edit or auto message creates the worktree, as Start work does.
    let created = chat_workdir(&state, &chat_request("local:1", TrustMode::Auto))
        .await
        .expect("workdir");
    let worktree = match created {
        Some(agents::Workdir::TaskWorktree(path)) => path,
        other => panic!("auto should create and use the worktree, got {other:?}"),
    };
    assert!(worktree.is_dir(), "{}", worktree.display());
    assert_eq!(
        patch_root(Some(&agents::Workdir::TaskWorktree(worktree.clone()))),
        Some(worktree.clone())
    );

    // A later edit message reuses the same worktree.
    let reused = chat_workdir(&state, &chat_request("local:1", TrustMode::Edit))
        .await
        .expect("workdir");
    assert_eq!(reused, Some(agents::Workdir::TaskWorktree(worktree)));

    // A chat that is not about a task of the workspace stays read-only in the project.
    let unknown = chat_workdir(&state, &chat_request("local:99", TrustMode::Auto))
        .await
        .expect("workdir");
    assert!(matches!(unknown, Some(agents::Workdir::Project(_))));
    fs::remove_dir_all(path).expect("cleanup");
}
