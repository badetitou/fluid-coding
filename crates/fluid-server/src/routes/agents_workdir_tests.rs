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
async fn a_chat_message_creates_the_task_worktree_unless_it_is_task() {
    let path = start_work_workspace();
    let state = AppState::try_new_in(path.clone()).expect("state");

    // Task never creates a worktree: the task stays read-only in the project.
    let proposed = chat_workdir(&state, &mut chat_request("local:1", TrustMode::Task))
        .await
        .expect("workdir");
    assert!(matches!(proposed, Some(agents::Workdir::Project(_))));

    // The first ask or auto message creates the worktree, as Start work does.
    let created = chat_workdir(&state, &mut chat_request("local:1", TrustMode::Auto))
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
    let reused = chat_workdir(&state, &mut chat_request("local:1", TrustMode::Ask))
        .await
        .expect("workdir");
    assert_eq!(reused, Some(agents::Workdir::TaskWorktree(worktree)));

    // An auto chat that is not about a task gets its own local task and worktree.
    let mut own = chat_request("chat", TrustMode::Auto);
    let owned = chat_workdir(&state, &mut own).await.expect("workdir");
    assert!(
        matches!(owned, Some(agents::Workdir::TaskWorktree(_))),
        "{owned:?}"
    );
    assert_ne!(own.task_key, "chat");
    assert!(
        state
            .workspace()
            .await
            .tasks
            .read()
            .await
            .get(&own.task_key)
            .is_some()
    );

    // An ask chat that is not about a task stays read-only in the project.
    let asked = chat_workdir(&state, &mut chat_request("chat", TrustMode::Ask))
        .await
        .expect("workdir");
    assert!(matches!(asked, Some(agents::Workdir::Project(_))));
    fs::remove_dir_all(path).expect("cleanup");
}
