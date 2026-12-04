//! The one place where a provider is chosen (ADR-0064 R4d). A kind maps to a plugin id, the plugin
//! comes from the registry snapshot, and a remote URL is matched by asking each plugin in board
//! preference order. Routes and the kernel call these and never branch on the provider themselves.

use fluid_core::{ForgeError, ForgeKind, ForgeRequest, ForgeResponse, PluginRegistry, TaskSource};

use super::{BoundForge, ForgeService, forge_error};
use crate::AppState;

/// Board order: auto resolution prefers the first forge whose plugin claims the remote.
const PREFERENCE: [ForgeKind; 2] = [ForgeKind::GitHub, ForgeKind::GitLab];

/// The registry id of a provider's plugin.
pub(crate) fn plugin_id(kind: ForgeKind) -> String {
    format!("forge:{}", kind.slug())
}

/// The plugin for `kind` from `registry`, bound to the kernel's accounts.
pub(crate) fn bind_in<'a>(
    service: &'a ForgeService,
    registry: &PluginRegistry,
    kind: ForgeKind,
) -> Result<BoundForge<'a>, ForgeError> {
    let id = plugin_id(kind);
    let plugin = registry
        .forge(&id)
        .ok_or_else(|| forge_error(&format!("forge plugin {id} is not available")))?;
    Ok(BoundForge::new(service, plugin))
}

/// The plugin for `kind` in the registry snapshot of this request.
pub(crate) async fn bind(state: &AppState, kind: ForgeKind) -> Result<BoundForge<'_>, ForgeError> {
    let snapshot = state.plugins().await;
    bind_in(state.forge(), &snapshot.registry, kind)
}

/// Answers one wire request: account changes stay in the kernel, review reads go to the plugin of
/// the account's provider.
pub(crate) async fn fetch(
    state: &AppState,
    request: &ForgeRequest,
) -> Result<ForgeResponse, ForgeError> {
    let snapshot = state.plugins().await;
    fetch_in(state.forge(), &snapshot.registry, request).await
}

pub(super) async fn fetch_in(
    service: &ForgeService,
    registry: &PluginRegistry,
    request: &ForgeRequest,
) -> Result<ForgeResponse, ForgeError> {
    match request {
        ForgeRequest::ListAccounts => {
            let accounts = service
                .accounts
                .read()
                .await
                .values()
                .map(|entry| entry.public.clone())
                .collect();
            Ok(ForgeResponse::Accounts(accounts))
        }
        ForgeRequest::AddAccount(input) => Ok(ForgeResponse::Account(
            service.add_account(input.clone()).await?,
        )),
        ForgeRequest::RemoveAccount { id } => {
            service.remove_account(id).await?;
            Ok(ForgeResponse::Removed { id: id.clone() })
        }
        ForgeRequest::ListReviews { account_id, state } => {
            let kind = service.account(account_id).await?.public.kind;
            bind_in(service, registry, kind)?
                .list_reviews(account_id, *state)
                .await
                .map(ForgeResponse::Reviews)
        }
        ForgeRequest::GetReview { account_id, id } => {
            let kind = service.account(account_id).await?.public.kind;
            bind_in(service, registry, kind)?
                .get_review(account_id, id)
                .await
                .map(ForgeResponse::Review)
        }
    }
}

/// The provider whose plugin claims `remote`, with the repository slug. `requested` narrows the
/// choice to one board source; `configured` is the project's provider allow-list by slug.
pub(crate) async fn resolve_remote(
    state: &AppState,
    remote: &str,
    requested: Option<TaskSource>,
    configured: impl Fn(&str) -> bool,
) -> Option<(ForgeKind, String)> {
    let snapshot = state.plugins().await;
    PREFERENCE.into_iter().find_map(|kind| {
        if requested.is_some_and(|source| source != kind.task_source()) || !configured(kind.slug())
        {
            return None;
        }
        let id = plugin_id(kind);
        let Some(plugin) = snapshot.registry.forge(&id) else {
            tracing::warn!(plugin = %id, "forge plugin is not bound; skipped when resolving the remote");
            return None;
        };
        plugin.repository_slug(remote).map(|slug| (kind, slug))
    })
}
