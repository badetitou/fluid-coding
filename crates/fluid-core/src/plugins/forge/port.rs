//! Forge port, manifests and pure validation.

use super::ops::*;
use super::types::*;
use crate::plugins::{
    CURRENT_CONTRACT_VERSION, PluginError, PluginHost, PluginKind, PluginManifest,
    PluginPermission, PluginRuntime,
};
use crate::{ChecksState, LinkedPullRequest, Task};
use serde_json::Value;
use std::{collections::BTreeMap, future::Future, pin::Pin};

/// The boxed future every async forge operation returns. It keeps `dyn ForgePort` usable without
/// `async-trait`, and `fluid-core` free of any async runtime.
pub type ForgeFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, ForgeError>> + Send + 'a>>;

fn refuse<'a, T: Send + 'a>(plugin: String, operation: ForgeOperation) -> ForgeFuture<'a, T> {
    Box::pin(async move { Err(ForgeError::unsupported(plugin, operation)) })
}

/// The one port for GitHub, GitLab and any later forge (ADR-0064 R4d). Accounts and secrets stay in
/// the kernel: each call receives the credentials of one account and keeps nothing. An operation a
/// plugin does not offer keeps its default body and answers `ForgeError::Unsupported`. HTTP lives
/// in the plugin's own crate layer, never here.
pub trait ForgePort: Send + Sync {
    fn manifest(&self) -> PluginManifest;

    /// The provider this plugin speaks for.
    fn kind(&self) -> ForgeKind;

    /// Whether the plugin offers `operation`, so a caller can refuse before it does any work.
    fn supports(&self, _operation: ForgeOperation) -> bool {
        true
    }

    /// The `owner/repo` (or `group/project`) slug when `remote` is a repository this forge hosts.
    /// Pure: it only reads the URL.
    fn repository_slug(&self, remote: &str) -> Option<String>;

    /// The board task of one issue payload. Pure.
    fn issue_task(&self, slug: &str, issue: &Value) -> Option<Task>;

    fn list_reviews<'a>(
        &'a self,
        _credentials: &'a ForgeCredentials,
        _state: Option<ForgeReviewState>,
    ) -> ForgeFuture<'a, Vec<ForgeReviewSummary>> {
        refuse(self.manifest().id, ForgeOperation::ListReviews)
    }

    fn get_review<'a>(
        &'a self,
        _credentials: &'a ForgeCredentials,
        _id: &'a str,
    ) -> ForgeFuture<'a, ForgeReviewDetail> {
        refuse(self.manifest().id, ForgeOperation::GetReview)
    }

    /// Open reviews of one repository, for the board's delivery status.
    fn open_reviews<'a>(
        &'a self,
        _credentials: &'a ForgeCredentials,
        _slug: &'a str,
    ) -> ForgeFuture<'a, Vec<ForgeReviewSummary>> {
        refuse(self.manifest().id, ForgeOperation::OpenReviews)
    }

    fn create_review<'a>(
        &'a self,
        _credentials: &'a ForgeCredentials,
        _slug: &'a str,
        _review: &'a NewReview,
    ) -> ForgeFuture<'a, CreatedReview> {
        refuse(self.manifest().id, ForgeOperation::CreateReview)
    }

    fn merge_review<'a>(
        &'a self,
        _credentials: &'a ForgeCredentials,
        _slug: &'a str,
        _number: u64,
    ) -> ForgeFuture<'a, ()> {
        refuse(self.manifest().id, ForgeOperation::MergeReview)
    }

    /// The requests linked to one task, with their CI checks.
    fn linked_pull_requests<'a>(
        &'a self,
        _credentials: &'a ForgeCredentials,
        _slug: &'a str,
        _task: &'a Task,
    ) -> ForgeFuture<'a, Vec<LinkedPullRequest>> {
        refuse(self.manifest().id, ForgeOperation::LinkedReviews)
    }

    /// The aggregated CI state of the requests linked to each task, by task key.
    fn linked_check_states<'a>(
        &'a self,
        _credentials: &'a ForgeCredentials,
        _slug: &'a str,
        _tasks: &'a [Task],
    ) -> ForgeFuture<'a, BTreeMap<String, ChecksState>> {
        refuse(self.manifest().id, ForgeOperation::LinkedReviews)
    }

    /// The open issues of one repository, as the forge's own JSON.
    fn list_issues<'a>(
        &'a self,
        _credentials: &'a ForgeCredentials,
        _slug: &'a str,
    ) -> ForgeFuture<'a, Vec<Value>> {
        refuse(self.manifest().id, ForgeOperation::ListIssues)
    }

    fn create_issue<'a>(
        &'a self,
        _credentials: &'a ForgeCredentials,
        _slug: &'a str,
        _issue: &'a NewIssue,
    ) -> ForgeFuture<'a, Value> {
        refuse(self.manifest().id, ForgeOperation::CreateIssue)
    }

    fn link_sub_issue<'a>(
        &'a self,
        _credentials: &'a ForgeCredentials,
        _slug: &'a str,
        _parent_number: u64,
        _child_id: u64,
    ) -> ForgeFuture<'a, ()> {
        refuse(self.manifest().id, ForgeOperation::LinkSubIssue)
    }

    fn close_issue<'a>(
        &'a self,
        _credentials: &'a ForgeCredentials,
        _slug: &'a str,
        _number: u64,
    ) -> ForgeFuture<'a, ()> {
        refuse(self.manifest().id, ForgeOperation::CloseIssue)
    }

    /// Starts a device sign-in. The kernel keeps the grant's device code and polls with it.
    fn device_start(&self) -> ForgeFuture<'_, DeviceGrant> {
        refuse(self.manifest().id, ForgeOperation::DeviceSignIn)
    }

    fn device_poll<'a>(&'a self, _device_code: &'a str) -> ForgeFuture<'a, DeviceStep> {
        refuse(self.manifest().id, ForgeOperation::DeviceSignIn)
    }
}

fn kind_slug(kind: ForgeKind) -> &'static str {
    kind.slug()
}

/// The number at the end of a canonical review id (`github:owner/repo#8`, `gitlab:group/proj!12`).
pub fn review_number(id: &str) -> Option<u64> {
    let (_, number) = id.rsplit_once(['#', '!'])?;
    number.parse::<u64>().ok().filter(|number| *number > 0)
}

/// Canonical, globally unique review id: `github:owner/repo#8` or `gitlab:group/proj!12`.
pub fn review_id(kind: ForgeKind, project: &str, number: u64) -> String {
    format!(
        "{}:{}{}{}",
        kind_slug(kind),
        project,
        review_separator(kind),
        number
    )
}

fn review_separator(kind: ForgeKind) -> char {
    match kind {
        ForgeKind::GitHub => '#',
        ForgeKind::GitLab => '!',
    }
}

/// Whether `id` is a review id of `kind`: its provider prefix and number separator both match.
/// Pure: the kernel uses it to refuse an id that belongs to another forge before acting on it.
pub fn review_id_is_of(kind: ForgeKind, id: &str) -> bool {
    id.strip_prefix(kind_slug(kind))
        .and_then(|rest| rest.strip_prefix(':'))
        .and_then(|rest| rest.rsplit_once(review_separator(kind)))
        .is_some_and(|(project, number)| {
            !project.is_empty() && !project.contains(['#', '!']) && number.parse::<u64>().is_ok()
        })
}

fn forge_error(message: impl Into<String>) -> PluginError {
    PluginError::new("forge", message)
}

/// Read-only manifest. A plain `github.com` / `gitlab.com` account needs no base URL.
pub fn forge_manifest(kind: ForgeKind) -> PluginManifest {
    PluginManifest {
        id: format!("forge:{}", kind_slug(kind)),
        label: match kind {
            ForgeKind::GitHub => "GitHub".into(),
            ForgeKind::GitLab => "GitLab".into(),
        },
        kind: PluginKind::Forge,
        version: "0.1.0".into(),
        capabilities: vec!["reviews:read".into()],
        config: None,
        runtime: PluginRuntime::Native,
        host: PluginHost::Server,
        entry: String::new(),
        permissions: vec![PluginPermission::NetworkOut, PluginPermission::ForgeRead],
        slots: Vec::new(),
        contract_version: CURRENT_CONTRACT_VERSION,
        consumes: Vec::new(),
        inspect: None,
    }
}

/// Declared-only manifest for the future comment/approve capability. No adapter implements it yet.
pub fn forge_write_manifest(kind: ForgeKind) -> PluginManifest {
    let mut manifest = forge_manifest(kind);
    manifest.id = format!("forge:{}:write", kind_slug(kind));
    manifest.label = format!("{} (write)", manifest.label);
    manifest.capabilities = vec!["reviews:write".into()];
    manifest.permissions = vec![
        PluginPermission::NetworkOut,
        PluginPermission::ForgeRead,
        PluginPermission::ForgeWrite,
    ];
    manifest
}

/// Accept `https` only, except `http://localhost` / `http://127.0.0.1` for self-hosted test setups.
/// A GitHub base URL must name a GitHub Enterprise host; plain `github.com` uses the default.
pub fn validate_base_url(kind: ForgeKind, url: Option<&str>) -> Result<(), PluginError> {
    let Some(raw) = url else {
        return Ok(());
    };
    if raw.is_empty() || raw.trim() != raw || raw.chars().any(char::is_whitespace) {
        return Err(forge_error("baseUrl must be a trimmed absolute URL"));
    }
    let (scheme, rest) = raw
        .split_once("://")
        .ok_or_else(|| forge_error("baseUrl must include an http(s) scheme"))?;
    let secure = match scheme {
        "https" => true,
        "http" => false,
        _ => return Err(forge_error("baseUrl must use http or https")),
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return Err(forge_error("baseUrl must have a host and no credentials"));
    }
    let host = authority
        .split(':')
        .next()
        .unwrap_or("")
        .trim_end_matches('.')
        .to_ascii_lowercase();
    if host.is_empty() {
        return Err(forge_error("baseUrl must have a host"));
    }
    if let Some((_, port)) = authority.split_once(':') {
        if port.parse::<u16>().is_err() {
            return Err(forge_error("baseUrl has an invalid port"));
        }
    }
    let local = host == "localhost" || host == "127.0.0.1";
    if !secure && !local {
        return Err(forge_error(
            "baseUrl must use https outside localhost test setups",
        ));
    }
    if kind == ForgeKind::GitHub
        && !local
        && (host == "github.com" || host.ends_with(".github.com"))
    {
        return Err(forge_error(
            "plain github.com uses the default base URL; set a GitHub Enterprise host",
        ));
    }
    Ok(())
}

/// Validate untrusted account input before the adapter stores the token. Errors never echo it.
pub fn validate_account_input(input: &ForgeAccountInput) -> Result<(), PluginError> {
    validate_base_url(input.kind, input.base_url.as_deref())?;
    if input.label.trim().is_empty() {
        return Err(forge_error("label must not be blank"));
    }
    if input.username.trim().is_empty() {
        return Err(forge_error("username must not be blank"));
    }
    if input.token.chars().count() < 8 {
        return Err(forge_error("token must be at least 8 characters"));
    }
    Ok(())
}
