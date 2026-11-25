use super::*;
use crate::change::ChangeBrief;
use serde_json::json;

fn sample_input() -> ForgeAccountInput {
    ForgeAccountInput {
        kind: ForgeKind::GitHub,
        label: "GitHub".into(),
        base_url: None,
        username: "octocat".into(),
        token: "ghp_12345678".into(),
        scopes: vec!["repo".into()],
    }
}

fn sample_account() -> ForgeAccount {
    ForgeAccount {
        id: "acct-gh".into(),
        kind: ForgeKind::GitHub,
        label: "GitHub".into(),
        base_url: None,
        username: "octocat".into(),
        auth_method: ForgeAuthMethod::Pat,
        scopes: vec!["repo".into()],
    }
}

fn sample_detail() -> ForgeReviewDetail {
    ForgeReviewDetail {
        summary: ForgeReviewSummary {
            id: review_id(ForgeKind::GitHub, "badetitou/fluid", 8),
            account_id: "acct-gh".into(),
            kind: ForgeKind::GitHub,
            title: "Add forge port".into(),
            author: "octocat".into(),
            state: ForgeReviewState::Open,
            source_branch: "forge-port".into(),
            target_branch: "main".into(),
            url: "https://github.com/badetitou/fluid/pull/8".into(),
            updated_at: "2026-11-25T10:00:00Z".into(),
        },
        body: "In my opinion this is brilliant".into(),
        files: vec![
            ForgeFileChange {
                path: "src/new.rs".into(),
                status: ForgeFileStatus::Added,
                additions: 12,
                deletions: 0,
                patch: None,
            },
            ForgeFileChange {
                path: "src/old.rs".into(),
                status: ForgeFileStatus::Removed,
                additions: 0,
                deletions: 7,
                patch: Some("@@ -1,7 +0,0 @@".into()),
            },
        ],
        commits: vec![ForgeCommit {
            sha: "abc123".into(),
            message: "wip".into(),
            author: "octocat".into(),
        }],
        checks: vec![
            ForgeCheck {
                name: "build".into(),
                status: ForgeCheckStatus::Passed,
                url: Some("https://github.com/badetitou/fluid/runs/1".into()),
            },
            ForgeCheck {
                name: "lint".into(),
                status: ForgeCheckStatus::Failed,
                url: None,
            },
        ],
    }
}

#[test]
fn review_ids_are_canonical_and_globally_unique() {
    assert_eq!(
        review_id(ForgeKind::GitHub, "badetitou/fluid", 8),
        "github:badetitou/fluid#8"
    );
    assert_eq!(
        review_id(ForgeKind::GitLab, "group/proj", 12),
        "gitlab:group/proj!12"
    );
}

#[test]
fn manifests_declare_native_read_only_and_future_write_permissions() {
    for (kind, id, label) in [
        (ForgeKind::GitHub, "forge:github", "GitHub"),
        (ForgeKind::GitLab, "forge:gitlab", "GitLab"),
    ] {
        let manifest = forge_manifest(kind);
        assert_eq!(manifest.id, id);
        assert_eq!(manifest.label, label);
        assert_eq!(manifest.kind, PluginKind::Forge);
        assert_eq!(manifest.version, "0.1.0");
        assert_eq!(manifest.runtime, PluginRuntime::Native);
        assert_eq!(manifest.host, PluginHost::Server);
        assert_eq!(
            manifest.permissions,
            vec![PluginPermission::NetworkOut, PluginPermission::ForgeRead]
        );
        assert!(!manifest.permissions.contains(&PluginPermission::ForgeWrite));
        manifest.validate().expect("read manifest is valid");

        let write = forge_write_manifest(kind);
        assert_eq!(write.id, format!("{id}:write"));
        assert_eq!(
            write.permissions,
            vec![
                PluginPermission::NetworkOut,
                PluginPermission::ForgeRead,
                PluginPermission::ForgeWrite,
            ]
        );
        write.validate().expect("write manifest is valid");
    }
}

#[test]
fn base_urls_accept_defaults_https_and_localhost_tests() {
    assert!(validate_base_url(ForgeKind::GitLab, None).is_ok());
    assert!(validate_base_url(ForgeKind::GitHub, None).is_ok());
    assert!(validate_base_url(ForgeKind::GitLab, Some("https://gitlab.example.com")).is_ok());
    assert!(validate_base_url(ForgeKind::GitLab, Some("http://localhost:8080")).is_ok());
    assert!(validate_base_url(ForgeKind::GitHub, Some("https://ghe.example.com")).is_ok());
}

#[test]
fn base_urls_reject_insecure_public_and_github_dot_com_overrides() {
    for (kind, url) in [
        (ForgeKind::GitLab, "http://gitlab.example.com"),
        (ForgeKind::GitHub, "https://github.com"),
        (ForgeKind::GitHub, "https://api.github.com"),
        (ForgeKind::GitHub, "http://github.com"),
        (ForgeKind::GitLab, "ftp://gitlab.example.com"),
        (ForgeKind::GitLab, "gitlab.example.com"),
        (ForgeKind::GitLab, "https://"),
        (ForgeKind::GitLab, "https://user@gitlab.example.com"),
        (ForgeKind::GitLab, "https://gitlab.example.com:abc"),
        (ForgeKind::GitLab, "https://gitlab.example.com/a b"),
    ] {
        assert!(
            validate_base_url(kind, Some(url)).is_err(),
            "expected {url} to be rejected"
        );
    }
}

#[test]
fn account_input_validation_rejects_blank_fields_and_short_tokens() {
    assert!(validate_account_input(&sample_input()).is_ok());
    let mut input = sample_input();
    input.label = "  ".into();
    assert!(validate_account_input(&input).is_err());
    input = sample_input();
    input.username = String::new();
    assert!(validate_account_input(&input).is_err());
    input = sample_input();
    input.token = "short".into();
    let error = validate_account_input(&input).expect_err("short token");
    assert!(!error.message.contains("short"));
    input = sample_input();
    input.base_url = Some("http://gitlab.example.com".into());
    assert!(validate_account_input(&input).is_err());
}

#[test]
fn token_is_redacted_in_debug_and_never_in_account_responses() {
    let input = sample_input();
    let debug = format!("{input:?}");
    assert!(debug.contains("***"));
    assert!(!debug.contains("ghp_12345678"));

    let response = ForgeResponse::Account(sample_account());
    let json = serde_json::to_string(&response).expect("serialize");
    assert!(!json.contains("token"));
    assert_eq!(
        serde_json::from_str::<ForgeResponse>(&json).expect("parse"),
        response
    );

    let accounts = ForgeResponse::Accounts(vec![sample_account()]);
    let json = serde_json::to_string(&accounts).expect("serialize");
    assert_eq!(
        serde_json::from_str::<ForgeResponse>(&json).expect("parse"),
        accounts
    );
}

#[test]
fn request_wire_shape_is_tagged_camel_case() {
    assert_eq!(
        serde_json::to_value(ForgeRequest::ListAccounts).expect("serialize"),
        json!({"kind": "listAccounts"})
    );
    let listed = ForgeRequest::ListReviews {
        account_id: "acct-gh".into(),
        state: Some(ForgeReviewState::Open),
    };
    assert_eq!(
        serde_json::to_value(&listed).expect("serialize"),
        json!({"kind": "listReviews", "accountId": "acct-gh", "state": "open"})
    );
    let without_state = serde_json::from_value::<ForgeRequest>(json!({
        "kind": "listReviews",
        "accountId": "acct-gh"
    }))
    .expect("parse");
    assert_eq!(
        without_state,
        ForgeRequest::ListReviews {
            account_id: "acct-gh".into(),
            state: None,
        }
    );

    let added = ForgeRequest::AddAccount(sample_input());
    let wire = serde_json::to_value(&added).expect("serialize");
    assert_eq!(
        wire,
        json!({
            "kind": "addAccount",
            "input": {
                "kind": "github",
                "label": "GitHub",
                "baseUrl": null,
                "username": "octocat",
                "token": "ghp_12345678",
                "scopes": ["repo"]
            }
        })
    );
    assert_eq!(
        serde_json::from_value::<ForgeRequest>(wire).expect("parse"),
        added
    );

    let got = ForgeRequest::GetReview {
        account_id: "acct-gh".into(),
        id: review_id(ForgeKind::GitHub, "badetitou/fluid", 8),
    };
    let wire = serde_json::to_value(&got).expect("serialize");
    assert_eq!(
        serde_json::from_value::<ForgeRequest>(wire).expect("parse"),
        got
    );
}

#[test]
fn response_wire_shape_is_tagged_camel_case() {
    let removed = ForgeResponse::Removed {
        id: "acct-gh".into(),
    };
    assert_eq!(
        serde_json::to_value(&removed).expect("serialize"),
        json!({"kind": "removed", "id": "acct-gh"})
    );
    let reviews = ForgeResponse::Reviews(vec![sample_detail().summary]);
    let wire = serde_json::to_value(&reviews).expect("serialize");
    assert!(wire["kind"] == "reviews" && wire["reviews"].is_array());
    assert_eq!(
        serde_json::from_value::<ForgeResponse>(wire).expect("parse"),
        reviews
    );
    let detail = ForgeResponse::Review(sample_detail());
    let wire = serde_json::to_value(&detail).expect("serialize");
    assert_eq!(
        serde_json::from_value::<ForgeResponse>(wire).expect("parse"),
        detail
    );
}

#[test]
fn change_brief_mapping_uses_existing_vocabulary_and_facts_only() {
    let brief_value = to_change_brief(&sample_detail());
    let brief: ChangeBrief =
        serde_json::from_value(brief_value.clone()).expect("known brief shape");
    assert_eq!(brief.id, "github:badetitou/fluid#8");
    assert_eq!(brief.base, "main");
    assert_eq!(brief.head.as_deref(), Some("forge-port"));
    assert_eq!(brief.created_at, "2026-11-25T10:00:00Z");
    assert_eq!(brief.files.len(), 2);
    assert_eq!(brief.files[0].status, crate::change::FileStatus::Added);
    assert_eq!(brief.files[0].additions, 12);
    assert_eq!(brief.files[1].status, crate::change::FileStatus::Deleted);
    assert_eq!(brief.files[1].deletions, 7);
    assert!(brief.files.iter().all(|file| file.old_path.is_none()));
    assert_eq!(brief.checks[0].status, crate::change::CheckStatus::Pass);
    assert_eq!(
        brief.checks[0].evidence,
        ["https://github.com/badetitou/fluid/runs/1"]
    );
    assert_eq!(brief.checks[1].status, crate::change::CheckStatus::Fail);
    assert_eq!(brief.risk.level, crate::change::RiskLevel::High);
    assert!(brief.symbols.changed.is_empty() && brief.cells.changed.is_empty());
    assert!(brief.tags.touched.is_empty());
    assert!(brief.intent.is_none() && brief.narrative.is_none());
    let json = brief_value.to_string();
    assert!(!json.contains("brilliant") && !json.contains("wip"));
}
