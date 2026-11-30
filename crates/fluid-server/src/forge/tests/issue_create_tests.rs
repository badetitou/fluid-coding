//! Issue creation through the token-bearing forge service.

use std::fs;

use fluid_core::ForgeKind;
use serde_json::json;

use super::{MockServer, add, input, temp_home};
use crate::forge::ForgeService;

#[tokio::test]
async fn github_issue_creation_posts_labels_and_keeps_the_token_server_side() {
    let mut mock = MockServer::start(ForgeKind::GitHub);
    let home = temp_home();
    let service = ForgeService::new(home.clone());
    let token = "ghp_create_secret_1234";
    let _ = add(
        &service,
        input(
            ForgeKind::GitHub,
            Some(format!("{}/api/v3", mock.base_url())),
            token,
        ),
    )
    .await;

    let issue = service
        .create_issue(
            ForgeKind::GitHub,
            "badetitou/fluid",
            "Created from board",
            "Body from board",
            &["agents".to_string()],
        )
        .await
        .expect("created issue");
    assert_eq!(issue["number"], 77);

    let writes = mock.writes();
    assert_eq!(writes.len(), 1);
    assert_eq!(writes[0].0, "/api/v3/repos/badetitou/fluid/issues");
    assert_eq!(
        writes[0].1,
        json!({ "title": "Created from board", "body": "Body from board", "labels": ["agents"] })
    );
    assert_eq!(mock.authorizations(), vec![format!("Bearer {token}")]);
    assert!(mock.paths().iter().all(|path| !path.contains(token)));
    mock.stop();
    fs::remove_dir_all(&home).expect("cleanup");
}

#[tokio::test]
async fn gitlab_issue_creation_encodes_the_project_and_joins_labels() {
    let mut mock = MockServer::start(ForgeKind::GitLab);
    let home = temp_home();
    let service = ForgeService::new(home.clone());
    let token = "glpat-create-secret-5678";
    let _ = add(
        &service,
        input(
            ForgeKind::GitLab,
            Some(format!("{}/api/v4", mock.base_url())),
            token,
        ),
    )
    .await;

    let issue = service
        .create_issue(
            ForgeKind::GitLab,
            "group/proj",
            "Created from board",
            "Body from board",
            &["agents".to_string(), "tasks".to_string()],
        )
        .await
        .expect("created issue");
    assert_eq!(issue["iid"], 31);

    let writes = mock.writes();
    assert_eq!(writes.len(), 1);
    assert_eq!(writes[0].0, "/api/v4/projects/group%2Fproj/issues");
    assert_eq!(
        writes[0].1,
        json!({ "title": "Created from board", "description": "Body from board", "labels": "agents,tasks" })
    );
    assert_eq!(mock.authorizations(), vec![format!("Bearer {token}")]);
    assert!(mock.paths().iter().all(|path| !path.contains(token)));
    mock.stop();
    fs::remove_dir_all(&home).expect("cleanup");
}

#[tokio::test]
async fn github_sub_issue_link_posts_the_child_id_under_the_parent() {
    let mut mock = MockServer::start(ForgeKind::GitHub);
    let home = temp_home();
    let service = ForgeService::new(home.clone());
    let _ = add(
        &service,
        input(
            ForgeKind::GitHub,
            Some(format!("{}/api/v3", mock.base_url())),
            "ghp_link_secret_9012",
        ),
    )
    .await;

    service
        .link_sub_issue(ForgeKind::GitHub, "badetitou/fluid", 135, 6694694221)
        .await
        .expect("linked sub-issue");

    let writes = mock.writes();
    assert_eq!(writes.len(), 1);
    assert_eq!(
        writes[0].0,
        "/api/v3/repos/badetitou/fluid/issues/135/sub_issues"
    );
    assert_eq!(writes[0].1, json!({ "sub_issue_id": 6694694221u64 }));
    mock.stop();
    fs::remove_dir_all(&home).expect("cleanup");
}

#[tokio::test]
async fn sub_issue_link_refuses_gitlab_and_invalid_references_without_a_request() {
    let mut mock = MockServer::start(ForgeKind::GitLab);
    let home = temp_home();
    let service = ForgeService::new(home.clone());
    let _ = add(
        &service,
        input(
            ForgeKind::GitLab,
            Some(format!("{}/api/v4", mock.base_url())),
            "glpat-link-secret-3456",
        ),
    )
    .await;

    assert!(
        service
            .link_sub_issue(ForgeKind::GitLab, "group/proj", 3, 9)
            .await
            .is_err()
    );
    assert!(
        service
            .link_sub_issue(ForgeKind::GitHub, "../etc", 3, 9)
            .await
            .is_err()
    );
    assert!(
        service
            .link_sub_issue(ForgeKind::GitHub, "a/b", 0, 9)
            .await
            .is_err()
    );
    assert!(mock.writes().is_empty());
    mock.stop();
    fs::remove_dir_all(&home).expect("cleanup");
}
