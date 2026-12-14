//! The widened Forge port: an operation a plugin does not offer is a typed error, credentials never
//! print their token, and the pure helpers the kernel picks plugins with.

use std::{
    future::Future,
    pin::pin,
    task::{Context, Poll, Waker},
};

use super::*;
use crate::{PluginError, PluginManifest, Task, TaskSource};
use serde_json::Value;

/// A plugin that implements nothing but what the trait requires.
struct Bare;

impl ForgePort for Bare {
    fn manifest(&self) -> PluginManifest {
        forge_manifest(ForgeKind::GitLab)
    }

    fn kind(&self) -> ForgeKind {
        ForgeKind::GitLab
    }

    fn repository_slug(&self, _remote: &str) -> Option<String> {
        None
    }

    fn issue_task(&self, _slug: &str, _issue: &Value) -> Option<Task> {
        None
    }
}

/// Futures from the default bodies are ready on first poll: no runtime is needed.
fn ready<T>(future: impl Future<Output = T>) -> T {
    let mut future = pin!(future);
    match future
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("a default operation must resolve without waiting"),
    }
}

fn credentials() -> ForgeCredentials {
    ForgeCredentials {
        account_id: "acct-gl-1".into(),
        kind: ForgeKind::GitLab,
        base_url: None,
        token: "glpat-secret-token".into(),
    }
}

#[test]
fn an_operation_a_plugin_does_not_offer_is_a_typed_error() {
    let credentials = credentials();
    let error = ready(Bare.close_issue(&credentials, "group/proj", 3)).expect_err("unsupported");
    assert_eq!(
        error,
        ForgeError::unsupported("forge:gitlab", ForgeOperation::CloseIssue)
    );
    assert!(error.is_unsupported());
    assert_eq!(
        error.message(),
        "forge:gitlab does not support closing issues"
    );
}

fn task() -> Task {
    serde_json::from_value(serde_json::json!({
        "version": 1, "key": "github:o/r#1", "source": "github", "number": 1,
        "title": "T", "status": "todo",
        "createdAt": "2026-12-01T00:00:00Z", "updatedAt": "2026-12-01T00:00:00Z",
    }))
    .expect("task")
}

#[test]
fn every_default_method_answers_unsupported_with_its_operation() {
    let c = credentials();
    let review = NewReview {
        title: "t".into(),
        body: "b".into(),
        head: "h".into(),
        base: "main".into(),
    };
    let issue = NewIssue {
        title: "t".into(),
        body: "b".into(),
        labels: vec![],
    };
    let task = task();
    let tasks = [task.clone()];
    let results: Vec<(ForgeOperation, ForgeError)> = vec![
        (
            ForgeOperation::ListReviews,
            ready(Bare.list_reviews(&c, None)).expect_err("list"),
        ),
        (
            ForgeOperation::GetReview,
            ready(Bare.get_review(&c, "gitlab:g/p!1")).expect_err("get"),
        ),
        (
            ForgeOperation::OpenReviews,
            ready(Bare.open_reviews(&c, "g/p")).expect_err("open"),
        ),
        (
            ForgeOperation::CreateReview,
            ready(Bare.create_review(&c, "g/p", &review)).expect_err("create review"),
        ),
        (
            ForgeOperation::MergeReview,
            ready(Bare.merge_review(&c, "g/p", 1)).expect_err("merge"),
        ),
        (
            ForgeOperation::RetargetReview,
            ready(Bare.retarget_review(&c, "g/p", 1, "main")).expect_err("retarget"),
        ),
        (
            ForgeOperation::LinkedReviews,
            ready(Bare.linked_pull_requests(&c, "g/p", &task)).expect_err("linked"),
        ),
        (
            ForgeOperation::LinkedReviews,
            ready(Bare.linked_check_states(&c, "g/p", &tasks)).expect_err("checks"),
        ),
        (
            ForgeOperation::ListIssues,
            ready(Bare.list_issues(&c, "g/p")).expect_err("issues"),
        ),
        (
            ForgeOperation::CreateIssue,
            ready(Bare.create_issue(&c, "g/p", &issue)).expect_err("create issue"),
        ),
        (
            ForgeOperation::LinkSubIssue,
            ready(Bare.link_sub_issue(&c, "g/p", 1, 2)).expect_err("sub-issue"),
        ),
        (
            ForgeOperation::CloseIssue,
            ready(Bare.close_issue(&c, "g/p", 1)).expect_err("close"),
        ),
        (
            ForgeOperation::DeviceSignIn,
            ready(Bare.device_start()).expect_err("device start"),
        ),
        (
            ForgeOperation::DeviceSignIn,
            ready(Bare.device_poll("code")).expect_err("device poll"),
        ),
    ];
    for (operation, error) in results {
        assert_eq!(error, ForgeError::unsupported("forge:gitlab", operation));
    }
}

#[test]
fn a_review_id_is_checked_against_its_provider_prefix_and_separator() {
    assert!(review_id_is_of(ForgeKind::GitHub, "github:o/r#8"));
    assert!(review_id_is_of(ForgeKind::GitLab, "gitlab:g/p!12"));
    assert!(!review_id_is_of(ForgeKind::GitHub, "gitlab:g/p!12"));
    assert!(!review_id_is_of(ForgeKind::GitHub, "github:o/r!8"));
    assert!(!review_id_is_of(ForgeKind::GitLab, "gitlab:g/p#8"));
    assert!(!review_id_is_of(ForgeKind::GitHub, "github:#8"));
    assert!(!review_id_is_of(ForgeKind::GitHub, "github:o/r#x"));
}

#[test]
fn a_plugin_error_is_not_unsupported_and_keeps_its_message() {
    let failed = ForgeError::from(PluginError::new("forge", "forge request failed"));
    assert!(!failed.is_unsupported());
    assert_eq!(failed.message(), "forge request failed");
    assert_eq!(failed.to_string(), "forge: forge request failed");
}

#[test]
fn credentials_and_device_secrets_never_print() {
    let debug = format!("{:?}", credentials());
    assert!(!debug.contains("glpat-secret-token"));
    assert!(debug.contains("acct-gl-1"));

    let grant = DeviceGrant {
        device_code: "device-secret".into(),
        user_code: "ABCD-1234".into(),
        verification_uri: "https://example.test/device".into(),
        expires_in: 900,
        interval: 5,
    };
    assert!(!format!("{grant:?}").contains("device-secret"));

    let identity = DeviceIdentity {
        label: "GitLab".into(),
        base_url: None,
        username: "alice".into(),
        scopes: vec!["api".into()],
        token: "identity-secret".into(),
    };
    assert!(!format!("{identity:?}").contains("identity-secret"));
}

#[test]
fn kinds_map_to_slugs_sources_and_back() {
    for kind in [ForgeKind::GitHub, ForgeKind::GitLab] {
        assert_eq!(kind.slug().parse::<ForgeKind>(), Ok(kind));
        assert_eq!(kind.task_source().forge(), Some(kind));
    }
    assert_eq!("forgejo".parse::<ForgeKind>(), Err(()));
    assert_eq!(TaskSource::Local.forge(), None);
    assert_eq!(ForgeKind::GitHub.account_prefix(), "acct-gh-");
}

#[test]
fn a_review_number_is_read_from_either_canonical_id() {
    assert_eq!(review_number("github:owner/repo#8"), Some(8));
    assert_eq!(review_number("gitlab:group/proj!12"), Some(12));
    assert_eq!(review_number("github:owner/repo#0"), None);
    assert_eq!(review_number("github:owner/repo"), None);
    assert_eq!(review_number("github:owner/repo#x"), None);
}
