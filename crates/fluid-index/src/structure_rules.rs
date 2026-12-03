//! Which language and which rules Structure runs with on a Model (ADR-0063 R3).

use std::{fs, io::ErrorKind, path::Path};

use fluid_core::{StructureProblem, StructureRulesSource};
use structure_model::{Language, RuleSet, StructureError, builtin_rules, parse_rules};

/// Code of the refusal when the Model holds a language Structure cannot classify.
pub const LANGUAGE_UNSUPPORTED: &str = "structure_language_unsupported";

/// The project's own rules, relative to the analysed root.
pub const RULES_FILE: &str = ".structure/rules.toml";

/// Why Structure does not run on this Model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// The Model's languages cannot all be classified; `skipped` names the blockers.
    Unsupported {
        skipped: Vec<String>,
        message: String,
    },
    /// The rules file is unreadable or invalid, or the analysis failed.
    Failed(StructureProblem),
}

pub(crate) struct Resolved {
    pub language_id: &'static str,
    pub rules: RuleSet,
    pub source: StructureRulesSource,
}

fn structure_language(model_language: &str) -> Option<Language> {
    match model_language {
        "java" => Some(Language::Java),
        "typescript" | "javascript" => Some(Language::TypeScript),
        "pharo" => Some(Language::Pharo),
        _ => None,
    }
}

fn language_id(language: Language) -> &'static str {
    match language {
        Language::Java => "java",
        Language::TypeScript => "typescript",
        Language::Pharo => "pharo",
    }
}

/// The one Structure language of a Model, or a refusal.
///
/// `structure-model` places every type entity of the Model with the rules of one language and cannot
/// skip entities of another, and the Model cannot be filtered without a second build. So a Model that
/// mixes a language Structure does not know (Rust, Python) or two Structure languages is refused as
/// a whole, instead of misclassifying part of it.
pub(crate) fn language_of(model_languages: &[String]) -> Result<Language, Refusal> {
    let known: Vec<Option<Language>> = model_languages
        .iter()
        .map(|language| structure_language(language))
        .collect();
    let unsupported: Vec<String> = model_languages
        .iter()
        .zip(&known)
        .filter(|(_, language)| language.is_none())
        .map(|(name, _)| name.clone())
        .collect();
    let mut distinct: Vec<Language> = known.iter().flatten().copied().collect();
    distinct.sort_by_key(|language| language_id(*language));
    distinct.dedup();
    let listed = model_languages.join(", ");
    if !unsupported.is_empty() {
        let message = if distinct.is_empty() {
            format!("Structure cannot classify any language of this Model ({listed}).")
        } else {
            let supported: Vec<&str> = model_languages
                .iter()
                .zip(&known)
                .filter(|(_, language)| language.is_some())
                .map(|(name, _)| name.as_str())
                .collect();
            format!(
                "Structure cannot classify {}; the Model also holds {} and cannot be filtered per language.",
                unsupported.join(", "),
                supported.join(", ")
            )
        };
        return Err(Refusal::Unsupported {
            skipped: unsupported,
            message,
        });
    }
    match distinct.as_slice() {
        [only] => Ok(*only),
        _ => Err(Refusal::Unsupported {
            skipped: model_languages.to_vec(),
            message: format!(
                "Structure classifies one language at a time; the Model has {listed}."
            ),
        }),
    }
}

/// `.structure/rules.toml` of `root` when present, else the built-in rules of `language`.
pub(crate) fn resolve(root: &Path, model_languages: &[String]) -> Result<Resolved, Refusal> {
    let language = language_of(model_languages)?;
    let path = root.join(RULES_FILE);
    let (rules, source) = match fs::read_to_string(&path) {
        Ok(text) => (parse_rules(&text), StructureRulesSource::File),
        Err(error) if error.kind() == ErrorKind::NotFound => {
            (builtin_rules(language), StructureRulesSource::Builtin)
        }
        Err(error) => {
            return Err(Refusal::Failed(StructureProblem {
                code: "structure_rules_unreadable".into(),
                message: format!("cannot read {}: {error}", path.display()),
            }));
        }
    };
    let rules = rules.map_err(|error| Refusal::Failed(problem(&error)))?;
    Ok(Resolved {
        language_id: language_id(language),
        rules,
        source,
    })
}

/// A Structure error as a typed problem; the code is Structure's, in snake_case.
pub(crate) fn problem(error: &StructureError) -> StructureProblem {
    StructureProblem {
        code: error.code().to_lowercase(),
        message: error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn languages(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn typescript_and_javascript_are_one_language() {
        let language = language_of(&languages(&["javascript", "typescript"]));
        assert!(matches!(language, Ok(Language::TypeScript)));
    }

    #[test]
    fn a_language_structure_does_not_know_refuses_the_whole_model() {
        let Err(Refusal::Unsupported { skipped, .. }) =
            language_of(&languages(&["python", "rust", "typescript"]))
        else {
            panic!("expected a refusal");
        };
        assert_eq!(skipped, ["python", "rust"]);
    }

    #[test]
    fn two_structure_languages_are_refused() {
        assert!(matches!(
            language_of(&languages(&["java", "typescript"])),
            Err(Refusal::Unsupported { .. })
        ));
    }

    #[test]
    fn an_invalid_rules_file_is_a_typed_failure() {
        let root =
            std::env::temp_dir().join(format!("fluid-structure-rules-{}", std::process::id()));
        fs::create_dir_all(root.join(".structure")).expect("dir");
        fs::write(root.join(RULES_FILE), "this is = not [valid").expect("rules");
        let Err(Refusal::Failed(problem)) = resolve(&root, &languages(&["typescript"])) else {
            panic!("expected a failure");
        };
        assert_eq!(problem.code, "structure_rules_parse");
        fs::remove_dir_all(root).expect("cleanup");
    }
}
