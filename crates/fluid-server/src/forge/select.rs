//! The one place where a provider is chosen (ADR-0064 R4d). A kind maps to a plugin id, the plugin
//! comes from the registry snapshot, and a remote URL is matched by asking each plugin in board
//! preference order. Routes and the kernel call these and never branch on the provider themselves.

use std::{collections::BTreeMap, sync::Arc};

use fluid_core::{
    ForgeError, ForgeKind, ForgePort, ForgeRequest, ForgeResponse, PluginRegistry, TaskSource,
};

use super::{BoundForge, ForgeService, forge_error};
use crate::{AppState, settings::model::builtin_forge_plugin};

/// Board order: auto resolution prefers the first forge whose plugin claims the remote.
const PREFERENCE: [ForgeKind; 2] = [ForgeKind::GitHub, ForgeKind::GitLab];

/// The plugin chosen per provider slug in the general settings; absent means the built-in.
pub(crate) type Chosen = BTreeMap<String, String>;

/// The registry id of a provider's plugin: the user's choice, else the built-in.
pub(crate) fn plugin_id(kind: ForgeKind, chosen: &Chosen) -> String {
    chosen
        .get(kind.slug())
        .cloned()
        .unwrap_or_else(|| builtin_forge_plugin(kind))
}

/// The bound plugin that serves `kind`. A chosen plugin that is missing, unbound or serves another
/// provider is a typed error and a log line, never a silent fallback to the built-in.
fn pick(
    registry: &PluginRegistry,
    kind: ForgeKind,
    chosen: &Chosen,
) -> Result<Arc<dyn ForgePort>, ForgeError> {
    let id = plugin_id(kind, chosen);
    let is_choice = chosen.contains_key(kind.slug());
    let Some(plugin) = registry.forge(&id) else {
        let message = if is_choice {
            format!(
                "the forge plugin {id} chosen for {} is not installed or not bound",
                kind.slug()
            )
        } else {
            format!("forge plugin {id} is not available")
        };
        tracing::error!(plugin = %id, provider = kind.slug(), "{message}");
        return Err(forge_error(&message).into());
    };
    if plugin.kind() != kind {
        let message = format!("the forge plugin {id} does not serve {}", kind.slug());
        tracing::error!(plugin = %id, provider = kind.slug(), "{message}");
        return Err(forge_error(&message).into());
    }
    Ok(plugin)
}

/// The plugin for `kind` from `registry`, bound to the kernel's accounts.
pub(crate) fn bind_in<'a>(
    service: &'a ForgeService,
    registry: &PluginRegistry,
    kind: ForgeKind,
    chosen: &Chosen,
) -> Result<BoundForge<'a>, ForgeError> {
    Ok(BoundForge::new(service, pick(registry, kind, chosen)?))
}

/// The choices saved in the general settings, read for one request.
fn chosen_in(state: &AppState) -> Chosen {
    crate::settings::read(&state.inner.settings_path).forge_plugins
}

/// The plugin for `kind` in the registry snapshot of this request.
pub(crate) async fn bind(state: &AppState, kind: ForgeKind) -> Result<BoundForge<'_>, ForgeError> {
    let snapshot = state.plugins().await;
    bind_in(state.forge(), &snapshot.registry, kind, &chosen_in(state))
}

/// Answers one wire request: account changes stay in the kernel, review reads go to the plugin of
/// the account's provider.
pub(crate) async fn fetch(
    state: &AppState,
    request: &ForgeRequest,
) -> Result<ForgeResponse, ForgeError> {
    let snapshot = state.plugins().await;
    fetch_in(
        state.forge(),
        &snapshot.registry,
        request,
        &chosen_in(state),
    )
    .await
}

pub(super) async fn fetch_in(
    service: &ForgeService,
    registry: &PluginRegistry,
    request: &ForgeRequest,
    chosen: &Chosen,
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
            bind_in(service, registry, kind, chosen)?
                .list_reviews(account_id, *state)
                .await
                .map(ForgeResponse::Reviews)
        }
        ForgeRequest::GetReview { account_id, id } => {
            let kind = service.account(account_id).await?.public.kind;
            bind_in(service, registry, kind, chosen)?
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
) -> Result<Option<(ForgeKind, String)>, ForgeError> {
    let snapshot = state.plugins().await;
    let chosen = chosen_in(state);
    for kind in PREFERENCE {
        if requested.is_some_and(|source| source != kind.task_source()) || !configured(kind.slug())
        {
            continue;
        }
        // `pick` logged why. A plugin the user chose that is gone is an error at use; a built-in
        // that is not bound is only skipped.
        let plugin = match pick(&snapshot.registry, kind, &chosen) {
            Ok(plugin) => plugin,
            Err(error) if chosen.contains_key(kind.slug()) => return Err(error),
            Err(_) => continue,
        };
        if let Some(slug) = plugin.repository_slug(remote) {
            return Ok(Some((kind, slug)));
        }
    }
    Ok(None)
}
