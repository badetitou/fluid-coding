//! Picks the session config option that selects a model, and the value that matches the model the
//! user chose. Pure: the agent decides what it advertises, and no match means "run anyway".

use agent_client_protocol::v1::schema::{
    SessionConfigId, SessionConfigKind, SessionConfigOption, SessionConfigOptionCategory,
    SessionConfigSelectOptions, SessionConfigValueId,
};

/// The `(option, value)` to send with `session/set_config_option` so the session uses `wanted`.
/// The value matches by id first, then by display name, ignoring case.
pub(super) fn select(
    options: &[SessionConfigOption],
    wanted: &str,
) -> Option<(SessionConfigId, SessionConfigValueId)> {
    let wanted = wanted.trim();
    options
        .iter()
        .filter(|option| option.category == Some(SessionConfigOptionCategory::Model))
        .find_map(|option| {
            let SessionConfigKind::Select(select) = &option.kind else {
                return None;
            };
            let choices: Vec<_> = match &select.options {
                SessionConfigSelectOptions::Ungrouped(choices) => choices.iter().collect(),
                SessionConfigSelectOptions::Grouped(groups) => groups
                    .iter()
                    .flat_map(|group| group.options.iter())
                    .collect(),
                _ => return None,
            };
            let by_id = choices.iter().find(|choice| &*choice.value.0 == wanted);
            let found = by_id.or_else(|| {
                choices
                    .iter()
                    .find(|choice| choice.name.eq_ignore_ascii_case(wanted))
            });
            found.map(|choice| (option.id.clone(), choice.value.clone()))
        })
}

#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;
