mod issue_close_tests;
mod issue_create_tests;
mod linked_tests;
mod mock;
mod review_create_tests;
mod review_tests;

pub(crate) use mock::MockServer;

use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use fluid_core::{
    ForgeAccountInput, ForgeAuthMethod, ForgeKind, ForgePort, ForgeRequest, ForgeResponse,
    PluginError,
};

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

#[test]
fn picks_the_target_branch_of_the_open_review_for_the_current_branch() {
    use fluid_core::{ForgeReviewState, ForgeReviewSummary};

    let review = |source: &str, target: &str, state: ForgeReviewState| ForgeReviewSummary {
        id: format!("github:repo#{source}"),
        account_id: "gh".into(),
        kind: ForgeKind::GitHub,
        title: "A review".into(),
        author: "alice".into(),
        state,
        source_branch: source.into(),
        target_branch: target.into(),
        draft: false,
        url: "https://github.test/repo/pull/1".into(),
        updated_at: "t".into(),
    };
    let reviews = vec![
        review("feature", "develop", ForgeReviewState::Open),
        review("other", "main", ForgeReviewState::Open),
        review("feature", "main", ForgeReviewState::Merged),
    ];

    assert_eq!(
        super::review_target_for_branch(&reviews, "feature"),
        Some("develop".into())
    );
    assert_eq!(super::review_target_for_branch(&reviews, "nope"), None);
}
