//! A project file written before ADR-0058 may still hold a legacy trust value (`propose`, `edit`).
//! Refusing it would stop the whole app at startup, so the loader ignores the value with a warning
//! and uses `task`, the most restrictive mode — never a wider inherited default.

use std::path::Path;

use fluid_core::TrustMode;
use serde_json::Value;

/// Replaces every invalid `settings.defaultTrust` and repo `trust` in a raw project file with
/// `task`, logging one warning per ignored value. Valid and absent values are left untouched.
pub(crate) fn ignore_invalid_trust(manifest: &mut Value, path: &Path) {
    if let Some(slot) = manifest
        .get_mut("settings")
        .and_then(|settings| settings.get_mut("defaultTrust"))
    {
        repair(slot, path, "settings.defaultTrust");
    }
    let Some(repos) = manifest.get_mut("repos").and_then(Value::as_array_mut) else {
        return;
    };
    for (index, repo) in repos.iter_mut().enumerate() {
        if let Some(slot) = repo.get_mut("trust").filter(|slot| !slot.is_null()) {
            repair(slot, path, &format!("repos[{index}].trust"));
        }
    }
}

/// Replaces one invalid trust value with `task`, logging a warning that names the file and field.
pub(crate) fn repair(slot: &mut Value, path: &Path, field: &str) {
    let valid = slot
        .as_str()
        .is_some_and(|value| value.parse::<TrustMode>().is_ok());
    if valid {
        return;
    }
    tracing::warn!(
        file = %path.display(),
        field,
        value = %slot,
        "ignoring invalid trust value in project file; using `task` (accepted values: task, ask, auto)"
    );
    *slot = Value::String(TrustMode::Task.as_str().to_string());
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn replaces_legacy_and_unknown_values_with_task() {
        let mut manifest = json!({
            "settings": { "defaultTrust": "edit" },
            "repos": [
                { "key": "a", "trust": "propose" },
                { "key": "b", "trust": 3 },
                { "key": "c", "trust": "auto" },
                { "key": "d" },
                { "key": "e", "trust": null }
            ]
        });
        ignore_invalid_trust(&mut manifest, Path::new("project.json"));
        assert_eq!(manifest["settings"]["defaultTrust"], "task");
        assert_eq!(manifest["repos"][0]["trust"], "task");
        assert_eq!(manifest["repos"][1]["trust"], "task");
        assert_eq!(manifest["repos"][2]["trust"], "auto");
        assert!(manifest["repos"][3].get("trust").is_none());
        assert!(manifest["repos"][4]["trust"].is_null());
    }

    #[test]
    fn leaves_a_file_without_trust_fields_untouched() {
        let mut manifest = json!({ "id": "x", "repos": "not-a-list" });
        let before = manifest.clone();
        ignore_invalid_trust(&mut manifest, Path::new("project.json"));
        assert_eq!(manifest, before);
    }
}
