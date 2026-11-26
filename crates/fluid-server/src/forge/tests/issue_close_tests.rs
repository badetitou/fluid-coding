//! Issue closing through the token-bearing forge service.

use std::fs;

use fluid_core::ForgeKind;
use serde_json::json;

use super::{MockServer, add, input, temp_home};
use crate::forge::ForgeService;

#[tokio::test]
async fn github_close_patches_the_issue_state() {
    let mut mock = MockServer::start(ForgeKind::GitHub);
    let home = temp_home();
    let service = ForgeService::new(home.clone());
    let token = "ghp_close_secret_1234";
    let base = Some(format!("{}/api/v3", mock.base_url()));
    let _ = add(&service, input(ForgeKind::GitHub, base, token)).await;

    service
        .close_issue(ForgeKind::GitHub, "badetitou/fluid", 12)
        .await
        .expect("closed issue");

    assert_eq!(
        mock.writes(),
        vec![(
            "/api/v3/repos/badetitou/fluid/issues/12".to_string(),
            json!({ "state": "closed" })
        )]
    );
    assert_eq!(mock.authorizations(), vec![format!("Bearer {token}")]);
    mock.stop();
    fs::remove_dir_all(&home).expect("cleanup");
}

#[tokio::test]
async fn gitlab_close_puts_the_state_event() {
    let mut mock = MockServer::start(ForgeKind::GitLab);
    let home = temp_home();
    let service = ForgeService::new(home.clone());
    let base = Some(format!("{}/api/v4", mock.base_url()));
    let _ = add(
        &service,
        input(ForgeKind::GitLab, base, "glpat-close-secret-5678"),
    )
    .await;

    service
        .close_issue(ForgeKind::GitLab, "group/proj", 3)
        .await
        .expect("closed issue");

    assert_eq!(
        mock.writes(),
        vec![(
            "/api/v4/projects/group%2Fproj/issues/3".to_string(),
            json!({ "state_event": "close" })
        )]
    );
    mock.stop();
    fs::remove_dir_all(&home).expect("cleanup");
}

#[tokio::test]
async fn a_refused_close_is_an_error_without_the_token() {
    let mut mock = MockServer::start(ForgeKind::GitHub);
    let home = temp_home();
    let service = ForgeService::new(home.clone());
    let token = "ghp_close_failure_secret";
    let base = Some(format!("{}/api/v3", mock.base_url()));
    let _ = add(&service, input(ForgeKind::GitHub, base, token)).await;

    // The mock only knows issue 12: any other number answers 404.
    let error = service
        .close_issue(ForgeKind::GitHub, "badetitou/fluid", 99)
        .await
        .expect_err("close must fail");
    assert!(!error.to_string().contains(token));
    mock.stop();
    fs::remove_dir_all(&home).expect("cleanup");
}

#[tokio::test]
async fn closing_without_an_account_or_with_a_bad_slug_fails() {
    let home = temp_home();
    let service = ForgeService::new(home.clone());
    assert!(
        service
            .close_issue(ForgeKind::GitHub, "owner/repo", 1)
            .await
            .is_err()
    );
    assert!(
        service
            .close_issue(ForgeKind::GitHub, "../etc", 1)
            .await
            .is_err()
    );
    let _ = fs::remove_dir_all(&home);
}
