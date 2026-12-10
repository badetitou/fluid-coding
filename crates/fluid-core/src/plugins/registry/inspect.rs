//! The `inspect` manifest field (ADR-0067): the entity sections an Analysis plugin contributes.

use serde::{Deserialize, Serialize};

use super::PluginError;

/// `inspect: { sections: [...] }`. A plugin without the field is never asked for a section.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InspectCapability {
    pub sections: Vec<InspectSectionDecl>,
}

/// One section a plugin offers.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InspectSectionDecl {
    /// Unique per plugin; lowercase letters, digits, `-` and `_`.
    pub id: String,
    pub title: String,
    /// Entity kinds the section applies to; absent means all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kinds: Option<Vec<String>>,
}

impl InspectSectionDecl {
    /// Whether the section applies to an entity of `kind`.
    pub fn applies_to(&self, kind: &str) -> bool {
        self.kinds
            .as_ref()
            .is_none_or(|kinds| kinds.iter().any(|candidate| candidate == kind))
    }
}

fn valid_section_id(id: &str) -> bool {
    id.chars()
        .next()
        .is_some_and(|first| first.is_ascii_lowercase() || first.is_ascii_digit())
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

impl InspectCapability {
    pub(super) fn validate(&self, plugin: &str) -> Result<(), PluginError> {
        let refuse = |message: String| Err(PluginError::new(plugin, message));
        let mut seen = std::collections::HashSet::new();
        for section in &self.sections {
            if !valid_section_id(&section.id) {
                return refuse(format!(
                    "inspect section id `{}` must be lowercase letters, digits, `-` or `_`",
                    section.id
                ));
            }
            if !seen.insert(section.id.as_str()) {
                return refuse(format!("inspect section id `{}` is duplicated", section.id));
            }
            if section.title.trim().is_empty() {
                return refuse(format!("inspect section `{}` needs a title", section.id));
            }
            let blank =
                |kinds: &Vec<String>| kinds.is_empty() || kinds.iter().any(|k| k.trim().is_empty());
            if section.kinds.as_ref().is_some_and(blank) {
                return refuse(format!(
                    "inspect section `{}` kinds must be non-empty strings",
                    section.id
                ));
            }
        }
        Ok(())
    }
}
