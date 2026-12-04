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

    for error in [
        ready(Bare.list_reviews(&credentials, None)).map(|_| ()),
        ready(Bare.merge_review(&credentials, "group/proj", 1)),
        ready(Bare.link_sub_issue(&credentials, "group/proj", 1, 2)),
        ready(Bare.device_start()).map(|_| ()),
        ready(Bare.device_poll("code")).map(|_| ()),
    ] {
        assert!(error.expect_err("unsupported").is_unsupported());
    }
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
