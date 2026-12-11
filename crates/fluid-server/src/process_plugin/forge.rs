//! `ProcessForge`: any installed `process` Forge manifest behind `ForgePort`, over the shared
//! JSON-RPC client. One `forge/<operation>` method per `ForgePort` operation (`forge_port.rs`). The
//! account's credentials travel in the params of the one call, after the handshake, and are redacted
//! from every log and error. `supports()` reads the manifest's capabilities (`forge/<operation>`).

use fluid_core::{
    ForgeCredentials, ForgeError, ForgeKind, ForgeOperation, ForgePort, PluginError, PluginManifest,
};
use serde::de::{DeserializeOwned, IgnoredAny};
use serde_json::Value;

use super::{
    client::call,
    error::ProcessError,
    forge_wire::{self as wire},
    spec::ProcessSpec,
};

pub(crate) struct ProcessForge {
    pub(super) manifest: PluginManifest,
    spec: ProcessSpec,
    pub(super) kind: ForgeKind,
    /// `config.host`: the host whose remotes this forge claims (`repository_slug`).
    pub(super) host: Option<String>,
}

/// The capability a manifest lists to offer `operation`.
pub(crate) fn capability(operation: ForgeOperation) -> &'static str {
    match operation {
        ForgeOperation::ListReviews => "forge/listReviews",
        ForgeOperation::GetReview => "forge/getReview",
        ForgeOperation::OpenReviews => "forge/openReviews",
        ForgeOperation::CreateReview => "forge/createReview",
        ForgeOperation::MergeReview => "forge/mergeReview",
        ForgeOperation::RetargetReview => "forge/retargetReview",
        ForgeOperation::LinkedReviews => "forge/linkedReviews",
        ForgeOperation::ListIssues => "forge/listIssues",
        ForgeOperation::CreateIssue => "forge/createIssue",
        ForgeOperation::LinkSubIssue => "forge/linkSubIssue",
        ForgeOperation::CloseIssue => "forge/closeIssue",
        ForgeOperation::DeviceSignIn => "forge/deviceSignIn",
    }
}

impl ProcessForge {
    /// `Err` is the reason the plugin stays unbound. `config.provider` (`github` or `gitlab`) names
    /// the provider whose accounts the plugin serves.
    pub(crate) fn from_manifest(
        manifest: PluginManifest,
        spec: ProcessSpec,
    ) -> Result<Self, String> {
        let config = manifest.config.clone().unwrap_or_default();
        let kind = config
            .get("provider")
            .and_then(Value::as_str)
            .and_then(|slug| slug.parse::<ForgeKind>().ok())
            .ok_or("its config has no `provider` (`github` or `gitlab`)")?;
        let host = config
            .get("host")
            .and_then(Value::as_str)
            .map(str::to_string);
        Ok(Self {
            manifest,
            spec,
            kind,
            host,
        })
    }

    /// One call: refuses an operation the manifest does not list before it starts a process, and
    /// reads a "method not found" answer as the same refusal.
    pub(super) async fn rpc<T: DeserializeOwned>(
        &self,
        operation: ForgeOperation,
        method: &str,
        credentials: Option<&ForgeCredentials>,
        params: Value,
        secrets: &[&str],
    ) -> Result<T, ForgeError> {
        let id = &self.manifest.id;
        if !self.supports(operation) {
            return Err(ForgeError::unsupported(id, operation));
        }
        let mut params = params;
        let mut hidden: Vec<String> = secrets.iter().map(ToString::to_string).collect();
        if let (Some(credentials), Some(object)) = (credentials, params.as_object_mut()) {
            object.insert("credentials".into(), wire::credentials(credentials));
            hidden.push(credentials.token.clone());
        }
        let fail = |error: ProcessError| {
            ForgeError::Failed(PluginError::new(id, format!("{id}: {error}")))
        };
        let reply = match call(&self.spec, method, params, &hidden).await {
            Ok(reply) => reply,
            Err(error) if error.is_method_not_found() => {
                return Err(ForgeError::unsupported(id, operation));
            }
            Err(error) => return Err(fail(error)),
        };
        serde_json::from_value(reply).map_err(|error| {
            fail(ProcessError::BadResult {
                message: format!("`{method}`: {error}"),
            })
        })
    }

    /// Like `rpc`, for an operation whose answer is ignored.
    pub(super) async fn rpc_unit(
        &self,
        operation: ForgeOperation,
        method: &str,
        credentials: &ForgeCredentials,
        params: Value,
    ) -> Result<(), ForgeError> {
        self.rpc::<IgnoredAny>(operation, method, Some(credentials), params, &[])
            .await
            .map(|_| ())
    }
}
