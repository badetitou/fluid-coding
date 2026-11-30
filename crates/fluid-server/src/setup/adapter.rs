//! Deterministic filesystem adapter plus optional, opt-in LLM wording enrichment.

use std::{
    collections::{BTreeMap, BTreeSet},
    process::Command,
};

use fluid_core::{
    PluginKind, SetupEnrichment, SetupError, SetupFacts, SetupPluginChoice, SetupPort,
    SetupProject, SetupProposal, SetupRepoProposal, SetupRequest, SetupSource, filter_plugins,
    languages_from_files, merge_enrichment, parse_chat, repo_key_from_path, validate_proposal,
    validate_root_text,
};

use super::{SetupScan, resolve_root, scan};

/// The offline adapter. It only reads the `SetupFacts` supplied by the route.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct FilesystemSetup;

#[derive(Debug, Clone)]
pub(crate) struct EnrichmentInput {
    pub(crate) text: String,
    pub(crate) name: String,
    pub(crate) plugin_ids: Vec<String>,
}

impl FilesystemSetup {
    /// LLM output is untrusted: only a safe project name and known plugin reasons survive.
    /// A missing, failing or invalid response is simply ignored, keeping setup offline-capable.
    pub(crate) fn enrich(input: EnrichmentInput) -> Option<SetupEnrichment> {
        let line = super::llm_command();
        let facts = serde_json::json!({
            "name": input.name,
            "chat": input.text,
            "pluginIds": input.plugin_ids,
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
                input.plugin_ids.contains(id) && !reason.trim().is_empty() && reason.len() <= 200
            })
            .map(|(id, reason)| (id, reason.trim().to_string()))
            .collect();
        (name.is_some() || !reasons.is_empty()).then_some(SetupEnrichment { name, reasons })
    }
}

impl SetupPort for FilesystemSetup {
    fn propose(
        &self,
        request: &SetupRequest,
        facts: &SetupFacts,
    ) -> Result<SetupProposal, SetupError> {
        let guided = request.guided();
        let hints = request.chat_text().map(parse_chat).unwrap_or_default();
        let raw_root = if !hints.root.is_empty() {
            hints.root.clone()
        } else {
            guided.root.trim().to_string()
        };
        let mut warnings = Vec::new();
        let mut questions = Vec::new();
        let resolved = if raw_root.is_empty() {
            None
        } else {
            resolve_root(&raw_root).ok()
        };
        let (root_text, observed) = match resolved {
            Some(root) => (root.to_string_lossy().to_string(), scan(&root)?),
            None => {
                if !raw_root.is_empty() {
                    warnings.push(format!(
                        "`{raw_root}` is not an existing directory; nothing was written."
                    ));
                    questions.push(format!(
                        "Which existing directory should be used for this project{}?",
                        if hints.name.is_empty() {
                            String::new()
                        } else {
                            format!(" `{}`", hints.name)
                        }
                    ));
                } else {
                    questions.push("Which local directory should this project use?".to_string());
                }
                let safe = if validate_root_text(&raw_root).is_ok() {
                    raw_root.clone()
                } else {
                    "project".to_string()
                };
                (safe, SetupScan::default())
            }
        };
        let name = first_nonblank(&[
            guided.name.trim(),
            hints.name.as_str(),
            basename(&root_text),
        ])
        .unwrap_or("project")
        .to_string();
        let all_languages = languages_from_files(&observed.files);
        let repos = if guided.repos.is_empty() {
            let checkouts = if observed.checkouts.is_empty() {
                vec![".".to_string()]
            } else {
                observed.checkouts
            };
            checkouts
                .into_iter()
                .map(|checkout| {
                    let prefix = format!("{checkout}/");
                    let files = observed
                        .files
                        .iter()
                        .filter(|file| checkout == "." || file.starts_with(&prefix))
                        .cloned()
                        .collect::<Vec<_>>();
                    SetupRepoProposal {
                        repo_key: if checkout == "." {
                            repo_key_from_path(&name)
                        } else {
                            repo_key_from_path(&checkout)
                        },
                        path: Some(checkout),
                        remote_url: None,
                        languages: if guided.languages.is_empty() {
                            languages_from_files(&files)
                        } else {
                            guided.languages.clone()
                        },
                    }
                })
                .collect()
        } else {
            guided
                .repos
                .iter()
                .map(|repo| SetupRepoProposal {
                    repo_key: repo.repo_key.clone(),
                    path: repo.path.clone(),
                    remote_url: repo.remote_url.clone(),
                    languages: if guided.languages.is_empty() {
                        all_languages.clone()
                    } else {
                        guided.languages.clone()
                    },
                })
                .collect()
        };
        let known_ids = facts
            .known_plugins
            .iter()
            .map(|manifest| manifest.id.clone())
            .collect::<Vec<_>>();
        let requested = if guided.plugins.is_empty() {
            suggest_plugins(&all_languages, &facts.known_plugins)
        } else {
            guided
                .plugins
                .iter()
                .cloned()
                .map(|id| SetupPluginChoice {
                    id,
                    enabled: true,
                    reason: "Selected in setup".to_string(),
                })
                .collect()
        };
        let (plugins, plugin_warnings) = filter_plugins(requested, &known_ids);
        warnings.extend(plugin_warnings);
        let mut proposal = SetupProposal {
            source: SetupSource::Deterministic,
            project: SetupProject {
                name,
                root: root_text,
            },
            kind: guided.kind,
            pharo_config: guided.pharo_config.clone(),
            repos,
            plugins,
            trust: guided.trust,
            task_provider: guided.task_provider,
            questions,
            warnings,
        };
        validate_proposal(&proposal, &known_ids)?;
        proposal = merge_enrichment(proposal, facts.enrichment.clone());
        Ok(proposal)
    }
}

fn first_nonblank<'a>(values: &[&'a str]) -> Option<&'a str> {
    values
        .iter()
        .copied()
        .find(|value| !value.trim().is_empty())
}

fn basename(root: &str) -> &str {
    root.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(root)
}

/// Suggest language manifests whose id matches a language actually found by the scan.
fn suggest_plugins(
    languages: &[String],
    manifests: &[fluid_core::PluginManifest],
) -> Vec<SetupPluginChoice> {
    let mut seen = BTreeSet::new();
    let mut choices = Vec::new();
    for manifest in manifests {
        if manifest.kind != PluginKind::Language || !manifest.permissions.is_empty() {
            continue;
        }
        let matches = languages.iter().any(|language| {
            manifest.id.starts_with(&format!("{language}-"))
                || manifest.label.eq_ignore_ascii_case(language)
        });
        if matches && seen.insert(manifest.id.clone()) {
            choices.push(SetupPluginChoice {
                id: manifest.id.clone(),
                enabled: true,
                reason: format!("Detected {} in the local scan", languages.join(", ")),
            });
        }
    }
    choices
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
    use fluid_core::TrustMode;

    #[test]
    fn command_argv_appends_or_places_the_prompt() {
        let (program, args) = command_argv("claude -p", "PROMPT").expect("argv");
        assert_eq!(program, "claude");
        assert_eq!(args, ["-p", "PROMPT"]);
        let (_, args) = command_argv("llm --prompt={prompt}", "PROMPT").expect("argv");
        assert_eq!(args, ["--prompt=PROMPT"]);
        assert!(command_argv(" ", "PROMPT").is_none());
    }

    #[test]
    fn basename_and_nonblank_helpers_are_safe_on_empty_input() {
        assert_eq!(basename("/work/fluid/"), "fluid");
        assert_eq!(basename(""), "");
        assert_eq!(first_nonblank(&[" ", "ok", "later"]), Some("ok"));
        assert_eq!(first_nonblank(&[" ", ""]), None);
    }

    #[test]
    fn untrusted_trust_default_is_propose() {
        assert_eq!(TrustMode::default(), TrustMode::Propose);
    }
}
