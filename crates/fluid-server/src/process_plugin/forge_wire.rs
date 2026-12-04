//! The wire shapes of the Forge operations whose `fluid-core` types carry no serde: the kernel's
//! types stay free of the process contract, and this module converts at the edge. Everything else
//! (`ForgeReviewSummary`, `ForgeReviewDetail`, `LinkedPullRequest`, `Task`, ...) is sent as is.

use fluid_core::{
    CreatedReview, DeviceGrant, DeviceIdentity, DeviceStep, ForgeCredentials, NewIssue, NewReview,
};
use serde::Deserialize;
use serde_json::{Value, json};

/// The account lent to one call, as the plugin receives it (in params only).
pub(super) fn credentials(credentials: &ForgeCredentials) -> Value {
    let mut value = json!({
        "accountId": credentials.account_id,
        "kind": credentials.kind.slug(),
        "token": credentials.token,
    });
    if let (Some(url), Some(object)) = (&credentials.base_url, value.as_object_mut()) {
        object.insert("baseUrl".into(), json!(url));
    }
    value
}

pub(super) fn new_review(review: &NewReview) -> Value {
    json!({
        "title": review.title, "body": review.body, "head": review.head, "base": review.base,
    })
}

pub(super) fn new_issue(issue: &NewIssue) -> Value {
    json!({ "title": issue.title, "body": issue.body, "labels": issue.labels })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct CreatedReviewWire {
    number: u64,
    url: String,
}

impl From<CreatedReviewWire> for CreatedReview {
    fn from(wire: CreatedReviewWire) -> Self {
        Self {
            number: wire.number,
            url: wire.url,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct DeviceGrantWire {
    device_code: String,
    user_code: String,
    verification_uri: String,
    expires_in: u64,
    interval: u64,
}

impl From<DeviceGrantWire> for DeviceGrant {
    fn from(wire: DeviceGrantWire) -> Self {
        Self {
            device_code: wire.device_code,
            user_code: wire.user_code,
            verification_uri: wire.verification_uri,
            expires_in: wire.expires_in,
            interval: wire.interval,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct IdentityWire {
    label: String,
    #[serde(default)]
    base_url: Option<String>,
    username: String,
    #[serde(default)]
    scopes: Vec<String>,
    token: String,
}

/// `{ "step": "pending" | "slowDown" | "denied" | "expired" | "authorized", ... }`.
#[derive(Deserialize)]
#[serde(tag = "step", rename_all = "camelCase")]
pub(super) enum DeviceStepWire {
    Pending,
    SlowDown {
        #[serde(default)]
        interval: Option<u64>,
    },
    Denied,
    Expired,
    Authorized {
        identity: IdentityWire,
    },
}

impl From<DeviceStepWire> for DeviceStep {
    fn from(wire: DeviceStepWire) -> Self {
        match wire {
            DeviceStepWire::Pending => Self::Pending,
            DeviceStepWire::SlowDown { interval } => Self::SlowDown(interval),
            DeviceStepWire::Denied => Self::Denied,
            DeviceStepWire::Expired => Self::Expired,
            DeviceStepWire::Authorized { identity } => Self::Authorized(DeviceIdentity {
                label: identity.label,
                base_url: identity.base_url,
                username: identity.username,
                scopes: identity.scopes,
                token: identity.token,
            }),
        }
    }
}

/// The `owner/repo` of `remote` when it points at `host` (`https://host/o/r.git`, `git@host:o/r`).
pub(super) fn slug_on_host(remote: &str, host: &str) -> Option<String> {
    let remote = remote.trim();
    let (authority, path) = match remote.split_once("://") {
        Some((_, rest)) => {
            let rest = rest.rsplit_once('@').map_or(rest, |(_, after)| after);
            rest.split_once('/')?
        }
        None => remote.split_once('@')?.1.split_once(':')?,
    };
    let name = authority.split(':').next()?;
    if !name.eq_ignore_ascii_case(host) {
        return None;
    }
    let slug = path.trim_matches('/');
    let slug = slug.strip_suffix(".git").unwrap_or(slug);
    (slug.contains('/') && !slug.starts_with('/') && !slug.ends_with('/')).then(|| slug.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slug_is_read_from_https_ssh_and_scp_remotes() {
        for remote in [
            "https://git.acme.test/team/app.git",
            "https://user@git.acme.test:8443/team/app",
            "ssh://git@git.acme.test/team/app.git",
            "git@git.acme.test:team/app.git",
        ] {
            assert_eq!(
                slug_on_host(remote, "git.acme.test").as_deref(),
                Some("team/app"),
                "{remote}"
            );
        }
        assert_eq!(
            slug_on_host("git@github.com:team/app.git", "git.acme.test"),
            None
        );
        assert_eq!(
            slug_on_host("https://git.acme.test/app", "git.acme.test"),
            None
        );
    }

    #[test]
    fn a_device_step_reads_each_variant() {
        let step = |text: &str| -> DeviceStep {
            serde_json::from_str::<DeviceStepWire>(text)
                .expect("step")
                .into()
        };
        assert_eq!(step(r#"{"step":"pending"}"#), DeviceStep::Pending);
        assert_eq!(
            step(r#"{"step":"slowDown","interval":9}"#),
            DeviceStep::SlowDown(Some(9))
        );
        assert_eq!(step(r#"{"step":"denied"}"#), DeviceStep::Denied);
        assert!(matches!(
            step(r#"{"step":"authorized","identity":{"label":"a","username":"u","token":"t"}}"#),
            DeviceStep::Authorized(_)
        ));
    }
}
