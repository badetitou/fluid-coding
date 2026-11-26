mod issue_create_tests;
mod mock;

pub(crate) use mock::MockServer;

use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use fluid_core::{
    ForgeAccountInput, ForgeAuthMethod, ForgeCheckStatus, ForgeFileStatus, ForgeKind, ForgePort,
    ForgeRequest, ForgeResponse, ForgeReviewState, PluginError, to_change_brief,
};
use serde_json::Value;

use super::{ForgeService, ensure_pat, forge_home_in, parse_review_id};

fn temp_home() -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let unique = NEXT.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "fluid-forge-{nanos}-{}-{unique}",
        std::process::id()
    ))
}

fn input(kind: ForgeKind, base_url: Option<String>, token: &str) -> ForgeAccountInput {
    ForgeAccountInput {
        kind,
        label: "Local".to_string(),
        base_url,
        username: "alice".to_string(),
        token: token.to_string(),
        scopes: vec!["api".to_string()],
    }
}

async fn add(service: &ForgeService, input: ForgeAccountInput) -> String {
    let response = service
        .fetch(&ForgeRequest::AddAccount(input))
        .await
        .expect("add");
    match response {
        ForgeResponse::Account(account) => account.id,
        other => panic!("unexpected response: {other:?}"),
    }
}

fn json(response: &ForgeResponse) -> String {
    serde_json::to_string(response).expect("forge response is serializable")
}

#[test]
fn forge_secrets_live_in_the_users_fluid_home() {
    let base = temp_home();
    assert_eq!(
        forge_home_in(&base),
        base.join(".fluid-coding").join("forge")
    );
}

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
    assert_eq!(unknown.message, super::UNKNOWN_REVIEW);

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
async fn account_round_trip_keeps_tokens_in_a_0600_file_outside_the_repo() {
    let home = temp_home();
    let token = "glpat-store-secret-5678";
    let service = ForgeService::new(home.clone());
    let id = add(
        &service,
        input(
            ForgeKind::GitLab,
            Some("https://gitlab.example.com".to_string()),
            token,
        ),
    )
    .await;
    assert_eq!(id, "acct-gl-1");

    let token_file = home.join("tokens").join(format!("{id}.token"));
    assert_eq!(fs::read_to_string(&token_file).expect("token file"), token);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&token_file)
            .expect("metadata")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
    }

    let response = service
        .fetch(&ForgeRequest::ListAccounts)
        .await
        .expect("list");
    let body = json(&response);
    assert!(!body.contains(token));
    assert!(body.contains("acct-gl-1"));
    let ForgeResponse::Accounts(accounts) = response else {
        panic!("unexpected response");
    };
    assert!(
        !serde_json::to_string(&accounts)
            .expect("accounts")
            .contains(token)
    );
    assert!(!format!("{:?}", accounts).contains(token));

    // A fresh service reloads metadata and the token without ever returning the secret.
    let reloaded = ForgeService::new(home.clone());
    let response = reloaded
        .fetch(&ForgeRequest::ListAccounts)
        .await
        .expect("reload");
    assert_eq!(json(&response), body);

    let removed = service
        .fetch(&ForgeRequest::RemoveAccount { id: id.clone() })
        .await
        .expect("remove");
    assert_eq!(
        json(&removed),
        format!(r#"{{"kind":"removed","id":"{id}"}}"#)
    );
    assert!(!json(&removed).contains(token));
    assert!(!token_file.exists());
    let empty = service
        .fetch(&ForgeRequest::ListAccounts)
        .await
        .expect("list");
    assert_eq!(json(&empty), r#"{"kind":"accounts","accounts":[]}"#);

    fs::remove_dir_all(&home).expect("cleanup");
}

#[tokio::test]
async fn invalid_input_traversal_and_oauth_are_rejected_without_leaking_tokens() {
    let home = temp_home();
    let service = ForgeService::new(home.clone());
    let token = "glpat-never-echo-me-9999";

    let bad_url = service
        .fetch(&ForgeRequest::AddAccount(input(
            ForgeKind::GitLab,
            Some("http://gitlab.example.com".to_string()),
            token,
        )))
        .await
        .expect_err("insecure base URL");
    assert!(!bad_url.message.contains(token));

    let github_url = service
        .fetch(&ForgeRequest::AddAccount(input(
            ForgeKind::GitHub,
            Some("https://github.com".to_string()),
            token,
        )))
        .await
        .expect_err("plain github.com base URL");
    assert!(!github_url.message.contains(token));

    let traversal = service
        .fetch(&ForgeRequest::RemoveAccount {
            id: "../outside".to_string(),
        })
        .await
        .expect_err("traversal id");
    assert_eq!(traversal.message, "invalid account id");
    assert!(!traversal.message.contains(token));

    let oauth: Result<(), PluginError> = ensure_pat(ForgeAuthMethod::OAuthDevice);
    assert_eq!(
        oauth.expect_err("oauth device").message,
        "oauth_device is not implemented"
    );

    let id = add(
        &service,
        input(ForgeKind::GitHub, None, "ghp_valid_secret_1234"),
    )
    .await;
    for invalid in [
        "gitlab:group/proj!12",
        "github:badetitou/fluid!8",
        "github:../secret#8",
        "github:badetitou/fluid#0",
        "nonsense",
    ] {
        let error = service
            .fetch(&ForgeRequest::GetReview {
                account_id: id.clone(),
                id: invalid.to_string(),
            })
            .await
            .expect_err("invalid review id");
        assert_eq!(error.message, "invalid review id");
    }
    assert!(parse_review_id(ForgeKind::GitHub, "github:badetitou/fluid#8").is_ok());

    let accounts = service
        .fetch(&ForgeRequest::ListAccounts)
        .await
        .expect("list");
    assert!(!json(&accounts).contains(token));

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
    let brief: Value = to_change_brief(&detail);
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
