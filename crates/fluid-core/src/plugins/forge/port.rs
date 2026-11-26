//! Forge port, manifests and pure validation.

use super::types::*;
use super::wire::*;
use crate::plugins::{
    CURRENT_CONTRACT_VERSION, PluginError, PluginHost, PluginKind, PluginManifest,
    PluginPermission, PluginRuntime,
};
use std::{future::Future, pin::Pin};

/// One port for GitHub and GitLab adapters (HTTP adapters live in upper layers). The object-safe
/// boxed future keeps `dyn ForgePort` usable without `async-trait`.
pub trait ForgePort: Send + Sync {
    fn manifest(&self) -> PluginManifest;

    fn fetch<'a>(
        &'a self,
        request: &'a ForgeRequest,
    ) -> Pin<Box<dyn Future<Output = Result<ForgeResponse, PluginError>> + Send + 'a>>;
}

fn kind_slug(kind: ForgeKind) -> &'static str {
    match kind {
        ForgeKind::GitHub => "github",
        ForgeKind::GitLab => "gitlab",
    }
}

/// Canonical, globally unique review id: `github:owner/repo#8` or `gitlab:group/proj!12`.
pub fn review_id(kind: ForgeKind, project: &str, number: u64) -> String {
    let separator = match kind {
        ForgeKind::GitHub => '#',
        ForgeKind::GitLab => '!',
    };
    format!("{}:{}{}{}", kind_slug(kind), project, separator, number)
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
