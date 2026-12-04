//! Opening a pull/merge request through the token-bearing forge service, against the forge mock.

use fluid_core::{ForgeKind, NewReview};
use serde_json::json;

use super::{MockServer, add, input, temp_home};
use crate::forge::ForgeService;

async fn service(kind: ForgeKind, mock: &MockServer) -> ForgeService {
    let service = ForgeService::new(temp_home());
    let suffix = match kind {
        ForgeKind::GitHub => "api/v3",
        ForgeKind::GitLab => "api/v4",
    };
    add(
        &service,
        input(
            kind,
            Some(format!("{}/{suffix}", mock.base_url())),
            "tok_review_secret_1234",
        ),
    )
    .await;
    service
}

fn review(head: &str) -> NewReview {
    NewReview {
        title: "Open from bar".into(),
        body: "Task body".into(),
        head: head.into(),
        base: "main".into(),
    }
}

#[tokio::test]
async fn github_creates_a_pull_request_from_the_task() {
    let mock = MockServer::start(ForgeKind::GitHub);
    let service = service(ForgeKind::GitHub, &mock).await;
    let created = service
        .create_review(ForgeKind::GitHub, "badetitou/fluid", &review("work"))
        .await
        .expect("created");
    assert_eq!(created.number, 21);
    assert_eq!(created.url, "https://github.com/badetitou/fluid/pull/21");
    assert_eq!(
        mock.writes(),
        vec![(
            "/api/v3/repos/badetitou/fluid/pulls".to_string(),
            json!({ "title": "Open from bar", "body": "Task body", "head": "work", "base": "main" })
        )]
    );
}

#[tokio::test]
async fn gitlab_creates_a_merge_request_from_the_task() {
    let mock = MockServer::start(ForgeKind::GitLab);
    let service = service(ForgeKind::GitLab, &mock).await;
    let created = service
        .create_review(ForgeKind::GitLab, "group/proj", &review("work"))
        .await
        .expect("created");
    assert_eq!(created.number, 4);
    assert!(created.url.ends_with("/merge_requests/4"));
    assert_eq!(
        mock.writes(),
        vec![(
            "/api/v4/projects/group%2Fproj/merge_requests".to_string(),
            json!({
                "title": "Open from bar",
                "description": "Task body",
                "source_branch": "work",
                "target_branch": "main"
            })
        )]
    );
}

#[tokio::test]
async fn an_existing_request_is_reported_with_the_forges_message() {
    let github = MockServer::start(ForgeKind::GitHub);
    let error = service(ForgeKind::GitHub, &github)
        .await
        .create_review(ForgeKind::GitHub, "badetitou/fluid", &review("dupe"))
        .await
        .expect_err("duplicate");
    assert!(error.message.contains("A pull request already exists"));

    let gitlab = MockServer::start(ForgeKind::GitLab);
    let error = service(ForgeKind::GitLab, &gitlab)
        .await
        .create_review(ForgeKind::GitLab, "group/proj", &review("dupe"))
        .await
        .expect_err("duplicate");
    assert!(
        error
            .message
            .contains("Another open merge request already exists")
    );
}

#[tokio::test]
async fn a_refused_token_is_reported_without_leaking_it() {
    for (kind, slug, message) in [
        (ForgeKind::GitHub, "badetitou/fluid", "Bad credentials"),
        (ForgeKind::GitLab, "group/proj", "401 Unauthorized"),
    ] {
        let mock = MockServer::start(kind);
        let error = service(kind, &mock)
            .await
            .create_review(kind, slug, &review("denied"))
            .await
            .expect_err("refused");
        assert!(error.message.contains(message), "{}", error.message);
        assert!(error.message.contains("check account permissions"));
        assert!(!error.message.contains("tok_review_secret"));
    }
}

#[tokio::test]
async fn no_connected_account_is_an_error() {
    let service = ForgeService::new(temp_home());
    let error = service
        .create_review(ForgeKind::GitHub, "badetitou/fluid", &review("work"))
        .await
        .expect_err("no account");
    assert!(error.message.contains("no matching forge account"));
}
