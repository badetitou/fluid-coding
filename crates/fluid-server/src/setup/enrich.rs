//! Optional, opt-in LLM wording enrichment. The LLM never supplies facts or permissions.

use std::{collections::BTreeMap, process::Command};

use fluid_core::SetupEnrichment;

#[derive(Debug, Clone)]
pub(crate) struct EnrichmentInput {
    pub(crate) text: String,
    pub(crate) name: String,
    pub(crate) plugin_ids: Vec<String>,
}

impl EnrichmentInput {
    /// LLM output is untrusted: only a safe project name and known plugin reasons survive.
    /// A missing, failing or invalid response is simply ignored, keeping setup offline-capable.
    pub(crate) fn enrich(self) -> Option<SetupEnrichment> {
        let line = super::llm_command();
        let facts = serde_json::json!({
            "name": self.name,
            "chat": self.text,
            "pluginIds": self.plugin_ids,
        });
        let prompt = format!(
            "Return JSON with optional fields `name` (short project name) and `reasons` \
             (object mapping known plugin ids to one short reason). Do not add paths, files, \
             repos, languages or permissions. Facts: {facts}"
        );
        let (program, args) = command_argv(&line, &prompt)?;
        let output = Command::new(program).args(&args).output().ok()?;
        if !output.status.success() {
            return None;
        }
        let text = String::from_utf8_lossy(&output.stdout);
        let parsed: SetupEnrichment = serde_json::from_str(text.trim()).ok()?;
        let name = parsed.name.and_then(|value| {
            let value = value.trim().to_string();
            let safe = !value.is_empty()
                && value.len() <= 128
                && !value.contains(['/', '\\'])
                && !value.split_whitespace().any(|part| part == "..");
            safe.then_some(value)
        });
        let reasons: BTreeMap<String, String> = parsed
            .reasons
            .into_iter()
            .filter(|(id, reason)| {
                self.plugin_ids.contains(id) && !reason.trim().is_empty() && reason.len() <= 200
            })
            .map(|(id, reason)| (id, reason.trim().to_string()))
            .collect();
        (name.is_some() || !reasons.is_empty()).then_some(SetupEnrichment { name, reasons })
    }
}

/// Split on whitespace, replace `{prompt}` in place or append it. No shell is involved.
fn command_argv(line: &str, prompt: &str) -> Option<(String, Vec<String>)> {
    let mut tokens = line.split_whitespace();
    let program = tokens.next()?.to_string();
    if program.is_empty() {
        return None;
    }
    let mut args = Vec::new();
    let mut inserted = false;
    for token in tokens {
        if token.contains("{prompt}") {
            args.push(token.replace("{prompt}", prompt));
            inserted = true;
        } else {
            args.push(token.to_string());
        }
    }
    if !inserted {
        args.push(prompt.to_string());
    }
    Some((program, args))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_argv_appends_or_places_the_prompt() {
        let (program, args) = command_argv("claude -p", "PROMPT").expect("argv");
        assert_eq!(program, "claude");
        assert_eq!(args, ["-p", "PROMPT"]);
        let (_, args) = command_argv("llm --prompt={prompt}", "PROMPT").expect("argv");
        assert_eq!(args, ["--prompt=PROMPT"]);
        assert!(command_argv(" ", "PROMPT").is_none());
    }
}
