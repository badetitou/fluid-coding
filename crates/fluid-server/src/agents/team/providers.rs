//! Maps a team member's `provider_id` (an agent registry id) to the ACP command to spawn, the way the
//! Fluid Agent maps the selected provider: a saved command wins over the provider's default.

use crate::settings::model::{GeneralSettings, PROVIDERS, provider_label, upgrade_saved_command};

use crate::agents::{CLAUDE_CODE_ID, FAKE_ID, FLUID_ID, OPENCODE_ID};

/// What `acp::run` needs to start one member.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Resolved {
    /// The settings provider id (`claude`, `opencode`, ...).
    pub(super) provider: String,
    pub(super) label: String,
    pub(super) command: String,
    pub(super) model: Option<String>,
}

const NO_PROVIDER: &str = "No LLM provider selected. Choose one in Settings → General, then save.";

/// `registry_id` is a registry id (`fluid`, `opencode`, `claude-code`) or a settings provider id.
/// `fluid` follows the provider selected in General settings. `model` is the member's model, else
/// the one saved for the provider; an unusable name refuses the run before anything spawns.
pub(super) fn resolve(
    settings: &GeneralSettings,
    registry_id: &str,
    model: Option<&str>,
) -> Result<Resolved, String> {
    let provider = match registry_id {
        FLUID_ID => settings.selected.clone().ok_or(NO_PROVIDER)?,
        OPENCODE_ID => "opencode".to_string(),
        CLAUDE_CODE_ID => "claude".to_string(),
        FAKE_ID => return Err("the `fake` test agent has no ACP command".into()),
        other => other.to_string(),
    };
    let command = command_for(settings, &provider)
        .ok_or_else(|| format!("no ACP command is configured for provider `{provider}`"))?;
    let model = super::super::fluid::run_model(settings, &provider, model)?;
    Ok(Resolved {
        label: provider_label(&provider).unwrap_or(&provider).to_string(),
        provider,
        command,
        model,
    })
}

fn command_for(settings: &GeneralSettings, provider: &str) -> Option<String> {
    if let Some(saved) = settings.commands.get(provider) {
        return (!saved.trim().is_empty()).then(|| upgrade_saved_command(provider, saved));
    }
    PROVIDERS
        .iter()
        .find(|known| known.id == provider)
        .map(|known| known.default_command.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_ids_map_to_provider_commands_and_saved_commands_win() {
        let mut settings = GeneralSettings::default();
        let claude = resolve(&settings, "claude-code", None).expect("claude");
        assert_eq!(
            (claude.provider.as_str(), claude.command.as_str()),
            ("claude", "claude-agent-acp")
        );
        assert_eq!(
            resolve(&settings, "opencode", None)
                .expect("opencode")
                .command,
            "opencode acp"
        );
        settings
            .commands
            .insert("claude".into(), "my-claude --acp".into());
        assert_eq!(
            resolve(&settings, "claude-code", None)
                .expect("saved")
                .command,
            "my-claude --acp"
        );
        settings.commands.insert("claude".into(), "  ".into());
        assert!(resolve(&settings, "claude-code", None).is_err());
    }

    #[test]
    fn fluid_needs_a_selection_and_fake_has_no_command() {
        let mut settings = GeneralSettings::default();
        assert!(
            resolve(&settings, "fluid", None)
                .expect_err("none")
                .contains("Settings")
        );
        settings.selected = Some("opencode".into());
        assert_eq!(
            resolve(&settings, "fluid", None)
                .expect("selected")
                .provider,
            "opencode"
        );
        assert!(resolve(&settings, "fake", None).is_err());
        assert!(resolve(&settings, "gpt-9", None).is_err());
    }

    #[test]
    fn the_member_model_is_validated_and_applied() {
        let settings = GeneralSettings::default();
        let resolved = resolve(&settings, "claude-code", Some("opus")).expect("model");
        assert_eq!(resolved.model.as_deref(), Some("opus"));
        assert!(resolve(&settings, "claude-code", Some("a; b")).is_err());
    }
}
