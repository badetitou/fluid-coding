//! Sensitive setup permissions. Mirrors `setupPermissionSchema` in the zod contracts.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::{PluginManifest, PluginPermission};

use super::{SetupError, SetupPluginChoice, SetupProposal};

/// Capability that the user must grant explicitly before Apply (ADR-0015).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum SetupPermission {
    #[serde(rename = "workspace:write")]
    WorkspaceWrite,
    #[serde(rename = "network:out")]
    NetworkOut,
    #[serde(rename = "process:spawn")]
    ProcessSpawn,
}

impl SetupPermission {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::WorkspaceWrite => "workspace:write",
            Self::NetworkOut => "network:out",
            Self::ProcessSpawn => "process:spawn",
        }
    }

    /// Only declared sensitive plugin capabilities become setup permissions. Everything else stays
    /// inside the plugin host and cannot be granted through this wire contract.
    pub fn from_plugin(permission: PluginPermission) -> Option<Self> {
        match permission {
            PluginPermission::WorkspaceWrite => Some(Self::WorkspaceWrite),
            PluginPermission::NetworkOut => Some(Self::NetworkOut),
            PluginPermission::ProcessSpawn => Some(Self::ProcessSpawn),
            _ => None,
        }
    }
}

impl std::fmt::Display for SetupPermission {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// Sensitive permissions declared by the manifests of enabled plugins, never by the LLM.
pub fn permissions_from_plugins(
    choices: &[SetupPluginChoice],
    manifests: &[PluginManifest],
) -> Vec<SetupPermission> {
    let enabled = choices
        .iter()
        .filter(|choice| choice.enabled)
        .map(|choice| choice.id.as_str())
        .collect::<BTreeSet<_>>();
    let mut permissions = BTreeSet::new();
    for manifest in manifests {
        if !enabled.contains(manifest.id.as_str()) {
            continue;
        }
        for permission in &manifest.permissions {
            if let Some(permission) = SetupPermission::from_plugin(*permission) {
                permissions.insert(permission);
            }
        }
    }
    permissions.into_iter().collect()
}

/// Permissions the user still has to allow. Derived from declarations, not from proposal text.
pub fn missing_permissions(proposal: &SetupProposal, manifests: &[PluginManifest]) -> Vec<String> {
    permissions_from_plugins(&proposal.plugins, manifests)
        .iter()
        .map(|permission| permission.as_str().to_string())
        .collect()
}

/// A proposal may list only permissions that an enabled plugin actually declares.
pub fn validate_declared_permissions(
    proposal: &SetupProposal,
    manifests: &[PluginManifest],
) -> Result<(), SetupError> {
    let declared = permissions_from_plugins(&proposal.plugins, manifests);
    match proposal
        .permissions
        .iter()
        .find(|permission| !declared.contains(permission))
    {
        Some(permission) => Err(SetupError::UnknownPermission(
            permission.as_str().to_string(),
        )),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PluginKind;

    fn manifest(id: &str, permissions: Vec<PluginPermission>) -> PluginManifest {
        PluginManifest {
            id: id.to_string(),
            label: id.to_string(),
            kind: PluginKind::Tools,
            version: "1".to_string(),
            capabilities: Vec::new(),
            config: None,
            runtime: Default::default(),
            host: Default::default(),
            entry: String::new(),
            permissions,
            slots: Vec::new(),
            contract_version: 1,
            consumes: Vec::new(),
            inspect: None,
        }
    }

    #[test]
    fn wire_names_match_the_plugin_permission_vocabulary() {
        assert_eq!(
            serde_json::to_string(&SetupPermission::NetworkOut).expect("serialize"),
            "\"network:out\""
        );
        assert_eq!(
            SetupPermission::from_plugin(PluginPermission::WorkspaceWrite),
            Some(SetupPermission::WorkspaceWrite)
        );
        assert_eq!(
            SetupPermission::from_plugin(PluginPermission::TasksRead),
            None
        );
    }

    #[test]
    fn only_enabled_declarations_become_permissions() {
        let manifests = [manifest(
            "pharo-live",
            vec![
                PluginPermission::NetworkOut,
                PluginPermission::ProcessSpawn,
                PluginPermission::TasksRead,
            ],
        )];
        let choices = [SetupPluginChoice {
            id: "pharo-live".to_string(),
            enabled: true,
            reason: String::new(),
        }];
        assert_eq!(
            permissions_from_plugins(&choices, &manifests),
            vec![SetupPermission::NetworkOut, SetupPermission::ProcessSpawn]
        );
        let disabled = [SetupPluginChoice {
            enabled: false,
            ..choices[0].clone()
        }];
        assert!(permissions_from_plugins(&disabled, &manifests).is_empty());
    }
}
