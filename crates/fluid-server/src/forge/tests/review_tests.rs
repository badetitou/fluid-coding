use fluid_core::{
    ForgeCheckStatus, ForgeFileStatus, ForgeKind, ForgePort, ForgeRequest, ForgeResponse,
    ForgeReviewState, to_change_brief,
};
use serde_json::Value;

use super::{MockServer, add, input, json, temp_home};
use crate::forge::ForgeService;
use std::fs;

#[tokio::test]
async fn github_list_and_get_map_canonical_ids_files_commits_and_checks() {
    let mut mock = MockServer::start(ForgeKind::GitHub);
    let home = temp_home();
    let service = ForgeService::new(home.clone());
    let token = "ghp_github_secret_1234";
    let id = add(
        &service,
        input(
            ForgeKind::GitHub,
            Some(format!("{}/api/v3", mock.base_url())),
            token,
        ),
    )
    .await;

    let response = service
        .fetch(&ForgeRequest::ListReviews {
            account_id: id.clone(),
            state: None,
        })
        .await
        .expect("list reviews");
    let reviews = match response {
        ForgeResponse::Reviews(reviews) => reviews,
        other => panic!("unexpected response: {other:?}"),
    };
    assert_eq!(reviews.len(), 2);
    assert_eq!(reviews[0].id, "github:badetitou/fluid#8");
    assert_eq!(reviews[0].state, ForgeReviewState::Open);
    assert_eq!(reviews[0].author, "octocat");
    assert_eq!(reviews[1].id, "github:badetitou/fluid#9");
    assert_eq!(reviews[1].state, ForgeReviewState::Merged);

    let merged = service
        .fetch(&ForgeRequest::ListReviews {
            account_id: id.clone(),
            state: Some(ForgeReviewState::Merged),
        })
        .await
        .expect("filtered reviews");
    assert_eq!(
        json(&merged),
        json(&ForgeResponse::Reviews(vec![reviews[1].clone()]))
    );

    let detail = service
        .fetch(&ForgeRequest::GetReview {
            account_id: id.clone(),
            id: "github:badetitou/fluid#8".to_string(),
        })
        .await
        .expect("review detail");
    let ForgeResponse::Review(detail) = detail else {
        panic!("unexpected response");
    };
    assert_eq!(detail.summary.id, "github:badetitou/fluid#8");
    assert_eq!(detail.summary.source_branch, "forge-port");
    assert_eq!(detail.body, "Review body from the author.");
    assert_eq!(detail.files.len(), 4);
    assert_eq!(detail.files[0].status, ForgeFileStatus::Added);
    assert_eq!(detail.files[0].additions, 12);
    assert_eq!(detail.files[1].status, ForgeFileStatus::Removed);
    assert_eq!(detail.files[2].status, ForgeFileStatus::Renamed);
    assert_eq!(detail.files[3].status, ForgeFileStatus::Modified);
    assert_eq!(detail.files[0].patch.as_deref(), Some("@@ -0,0 +1,12 @@"));
    assert_eq!(detail.commits.len(), 1);
    assert_eq!(detail.commits[0].sha, "abc123def");
    assert_eq!(detail.commits[0].author, "octocat");
    assert_eq!(detail.checks.len(), 2);
    assert_eq!(detail.checks[0].status, ForgeCheckStatus::Passed);
    assert_eq!(
        detail.checks[0].url.as_deref(),
        Some("https://github.com/badetitou/fluid/runs/1")
    );
    assert_eq!(detail.checks[1].status, ForgeCheckStatus::Pending);
    assert!(detail.checks[1].url.is_none());

    // Both check endpoints are unavailable for #9: degrade to a single Unknown check.
    let fallback = service
        .fetch(&ForgeRequest::GetReview {
            account_id: id.clone(),
            id: "github:badetitou/fluid#9".to_string(),
        })
        .await
        .expect("review fallback");
    let ForgeResponse::Review(fallback) = fallback else {
        panic!("unexpected response");
    };
    assert_eq!(fallback.checks.len(), 1);
    assert_eq!(fallback.checks[0].name, "checks");
    assert_eq!(fallback.checks[0].status, ForgeCheckStatus::Unknown);

    let unknown = service
        .fetch(&ForgeRequest::GetReview {
            account_id: id,
            id: "github:badetitou/fluid#99".to_string(),
        })
        .await
        .expect_err("unknown review");
    assert_eq!(unknown.message, crate::forge::UNKNOWN_REVIEW);

    assert!(mock.paths().iter().all(|path| !path.contains(token)));
    assert!(
        mock.authorizations()
            .iter()
            .all(|header| header == &format!("Bearer {token}"))
    );
    assert!(
        mock.paths()
            .iter()
            .any(|path| path.contains("/api/v3/repos/badetitou/fluid/pulls"))
    );
    mock.stop();
    fs::remove_dir_all(&home).expect("cleanup");
}

#[tokio::test]
async fn gitlab_list_and_get_map_states_and_encode_project_paths() {
    let mut mock = MockServer::start(ForgeKind::GitLab);
    let home = temp_home();
    let service = ForgeService::new(home.clone());
    let token = "glpat-gitlab_secret_1234";
    let id = add(
        &service,
        input(
            ForgeKind::GitLab,
            Some(format!("{}/api/v4", mock.base_url())),
            token,
        ),
    )
    .await;

    let response = service
        .fetch(&ForgeRequest::ListReviews {
            account_id: id.clone(),
            state: None,
        })
        .await
        .expect("list reviews");
    let ForgeResponse::Reviews(reviews) = response else {
        panic!("unexpected response");
    };
    assert_eq!(reviews.len(), 3);
    assert_eq!(reviews[0].id, "gitlab:group/proj!12");
    assert_eq!(reviews[0].state, ForgeReviewState::Open);
    assert_eq!(reviews[1].state, ForgeReviewState::Merged);
    assert_eq!(reviews[2].state, ForgeReviewState::Closed);
    assert_eq!(reviews[0].author, "alice");

    let detail = service
        .fetch(&ForgeRequest::GetReview {
            account_id: id,
            id: "gitlab:group/proj!12".to_string(),
        })
        .await
        .expect("review detail");
    let ForgeResponse::Review(detail) = detail else {
        panic!("unexpected response");
    };
    assert_eq!(detail.summary.id, "gitlab:group/proj!12");
    assert_eq!(detail.body, "MR body");
    assert_eq!(detail.files.len(), 3);
    assert_eq!(detail.files[0].status, ForgeFileStatus::Added);
    assert_eq!(
        (detail.files[0].additions, detail.files[0].deletions),
        (2, 0)
    );
    assert_eq!(detail.files[1].status, ForgeFileStatus::Removed);
    assert_eq!(
        (detail.files[1].additions, detail.files[1].deletions),
        (0, 2)
    );
    assert_eq!(detail.files[2].status, ForgeFileStatus::Renamed);
    assert_eq!(detail.commits.len(), 1);
    assert_eq!(detail.commits[0].sha, "abc123");
    assert_eq!(detail.checks.len(), 2);
    assert_eq!(detail.checks[0].status, ForgeCheckStatus::Passed);
    assert_eq!(
        detail.checks[0].url.as_deref(),
        Some("https://ci.example.com/1")
    );
    assert_eq!(detail.checks[1].status, ForgeCheckStatus::Pending);
    assert!(detail.checks[1].url.is_none());

    assert!(
        mock.paths()
            .iter()
            .any(|path| path.contains("group%2Fproj/merge_requests"))
    );
    assert!(mock.paths().iter().all(|path| !path.contains(token)));
    assert!(
        mock.authorizations()
            .iter()
            .all(|header| header == &format!("Bearer {token}"))
    );
    mock.stop();
    fs::remove_dir_all(&home).expect("cleanup");
}

#[tokio::test]
async fn gitlab_instance_root_gets_the_api_v4_suffix() {
    let mut mock = MockServer::start(ForgeKind::GitLab);
    let home = temp_home();
    let service = ForgeService::new(home.clone());
    let id = add(
        &service,
        input(
            ForgeKind::GitLab,
            Some(mock.base_url().to_string()),
            "glpat-base-url-secret",
        ),
    )
    .await;
    service
        .fetch(&ForgeRequest::ListReviews {
            account_id: id,
            state: None,
        })
        .await
        .expect("list reviews");
    assert!(
        mock.paths()
            .iter()
            .any(|path| path.starts_with("/api/v4/projects"))
    );
    mock.stop();
    fs::remove_dir_all(&home).expect("cleanup");
}

#[tokio::test]
async fn change_brief_maps_review_facts_without_body_text() {
    let mut mock = MockServer::start(ForgeKind::GitHub);
    let home = temp_home();
    let service = ForgeService::new(home.clone());
    let id = add(
        &service,
        input(
            ForgeKind::GitHub,
            Some(format!("{}/api/v3", mock.base_url())),
            "ghp_brief_secret_1234",
        ),
    )
    .await;
    let response = service
        .fetch(&ForgeRequest::GetReview {
            account_id: id,
            id: "github:badetitou/fluid#8".into(),
        })
        .await
        .expect("review");
    let ForgeResponse::Review(detail) = response else {
        panic!("expected a review response");
    };
    let brief: Value = serde_json::to_value(to_change_brief(&detail)).expect("serialize brief");
    assert_eq!(brief["id"], "github:badetitou/fluid#8");
    assert_eq!(brief["base"], "main");
    assert_eq!(brief["head"], "forge-port");
    assert_eq!(brief["files"][0]["status"], "added");
    assert_eq!(brief["files"][1]["status"], "deleted");
    assert_eq!(brief["checks"][0]["status"], "pass");
    assert_eq!(
        brief["checks"][0]["evidence"][0],
        "https://github.com/badetitou/fluid/runs/1"
    );
    assert_eq!(brief["checks"][1]["status"], "warn");
    assert!(
        brief["symbols"]["changed"]
            .as_array()
            .expect("changed")
            .is_empty()
    );
    assert!(
        brief["symbols"]["added"]
            .as_array()
            .expect("added")
            .is_empty()
    );
    assert!(
        brief["symbols"]["removed"]
            .as_array()
            .expect("removed")
            .is_empty()
    );
    assert!(!brief.to_string().contains("Review body from the author."));

    mock.stop();
    fs::remove_dir_all(&home).expect("cleanup");
}
