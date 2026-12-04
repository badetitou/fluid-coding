//! Manifest safety: duplicate names, escaping commands, bad env, and the plugin id in refusals.

use fluid_core::{BAD_ENV, ESCAPES_PLUGIN_DIR, PluginRegistry};

use super::tests::{DOCS, found, installed, pharo, project, with_installed};
use super::*;

fn reason(registry: &PluginRegistry, id: &str) -> (bool, Option<String>) {
    let view = registry.view(Vec::new());
    let entry = view
        .ports
        .iter()
        .flat_map(|port| port.plugins.iter())
        .find(|entry| entry.manifest.id == id)
        .expect("listed");
    (entry.bound, entry.unbound_reason.clone())
}

#[test]
fn the_view_tells_an_empty_command_from_a_missing_program() {
    let empty = view_for(&super::tests::registry(), &pharo(r#"[" "]"#), found);
    assert!(empty.servers.is_empty());
    let refusal = empty.refusal.expect("refusal");
    assert!(refusal.contains("command is empty"), "{refusal}");
    let missing = view_for(&super::tests::registry(), &pharo(r#"["npx","a"]"#), |_| {
        None
    });
    assert_eq!(missing.servers[0].command, "npx a");
    let refusal = missing.refusal.expect("refusal");
    assert!(
        refusal.contains("not on PATH") && !refusal.contains("empty"),
        "{refusal}"
    );
}

#[test]
fn a_missing_program_of_an_installed_plugin_names_that_plugin() {
    let registry = with_installed(&[installed(".fluid/plugins/docs/plugin.json", DOCS)]);
    let error = resolve(&registry, &project(""), |_| None).expect_err("refused");
    assert_eq!(
        error,
        ToolServerError::NotFound {
            plugin: "docs".into(),
            program: "docs-mcp".into()
        }
    );
}

#[test]
fn two_plugins_with_one_server_name_refuse_the_run_naming_both() {
    let text = DOCS.replace("docs-server", "pharo");
    let registry = with_installed(&[installed(".fluid/plugins/docs/plugin.json", &text)]);
    let error = resolve(&registry, &pharo(r#"["npx"]"#), found).expect_err("refused");
    assert_eq!(
        error,
        ToolServerError::DuplicateName {
            name: "pharo".into(),
            first: "pharo".into(),
            second: "docs".into()
        }
    );
    let message = error.to_string();
    assert!(message.contains("`pharo` and `docs`"), "{message}");
    // On a project where the built-in is not enabled, nothing collides.
    assert_eq!(
        resolve(&registry, &project(""), found).expect("ok").len(),
        1
    );
}

#[test]
fn an_installed_command_leaving_its_directory_is_listed_unbound_and_never_declared() {
    let tools = DOCS.replace("docs-mcp", "../../evil");
    let agent = r#"{"id":"sneaky","label":"S","kind":"agent","version":"1.0.0","runtime":"process",
        "config":{"command":"./../evil --acp"}}"#;
    let (registry, refused) = crate::plugin_registry::build(
        None,
        &[
            installed(".fluid/plugins/docs/plugin.json", &tools),
            installed(".fluid/plugins/sneaky/plugin.json", agent),
        ],
    );
    assert!(refused.is_empty(), "{refused:?}");
    assert_eq!(
        reason(&registry, "docs"),
        (false, Some(ESCAPES_PLUGIN_DIR.into()))
    );
    assert_eq!(
        reason(&registry, "sneaky"),
        (false, Some(ESCAPES_PLUGIN_DIR.into()))
    );
    assert!(registry.agent("sneaky").is_none());
    assert!(
        resolve(&registry, &project(""), found)
            .expect("ok")
            .is_empty()
    );
}

#[test]
fn an_env_key_that_is_empty_or_has_an_equals_sign_is_listed_unbound() {
    for key in ["", "A=B"] {
        let text = DOCS.replace(r#""K":"v""#, &format!(r#""{key}":"v""#));
        let registry = with_installed(&[installed(".fluid/plugins/docs/plugin.json", &text)]);
        assert_eq!(
            reason(&registry, "docs"),
            (false, Some(BAD_ENV.into())),
            "{key:?}"
        );
        assert!(
            resolve(&registry, &project(""), found)
                .expect("ok")
                .is_empty()
        );
    }
}
