//! Which rules Structure runs with on a Model (ADR-0063 R3).

use std::{fs, io::ErrorKind, path::Path};

use fluid_core::{StructureProblem, StructureRulesSource, StructureState};
use structure_model::{Model, RuleSet, StructureError, builtin_rules_for, parse_rules};

/// Code of the state when Structure itself refuses the Model (it holds no language).
pub const LANGUAGE_UNSUPPORTED: &str = "structure_language_unsupported";

/// The project's own rules, relative to the analysed root.
pub const RULES_FILE: &str = ".structure/rules.toml";

pub(crate) struct Resolved {
    pub rules: RuleSet,
    pub source: StructureRulesSource,
}

/// `.structure/rules.toml` of `root` when present, else the built-in rules of every language of
/// `model` (Rust, Java, TypeScript, Pharo dedicated; any other language the generic tier).
pub(crate) fn resolve(root: &Path, model: &Model) -> Result<Resolved, StructureProblem> {
    let path = root.join(RULES_FILE);
    let (rules, source) = match fs::read_to_string(&path) {
        Ok(text) => (parse_rules(&text), StructureRulesSource::File),
        Err(error) if error.kind() == ErrorKind::NotFound => {
            (builtin_rules_for(model), StructureRulesSource::Builtin)
        }
        Err(error) => {
            return Err(StructureProblem {
                code: "structure_rules_unreadable".into(),
                message: format!("cannot read {}: {error}", path.display()),
            });
        }
    };
    let rules = rules.map_err(|error| problem(&error))?;
    Ok(Resolved { rules, source })
}

/// A Structure error as a typed problem; the code is Structure's, in snake_case.
pub(crate) fn problem(error: &StructureError) -> StructureProblem {
    StructureProblem {
        code: error.code().to_lowercase(),
        message: error.to_string(),
    }
}

/// `unsupported` when Structure refused the Model itself, `failed` for anything else.
pub(crate) fn state_of(problem: &StructureProblem) -> StructureState {
    if problem.code == LANGUAGE_UNSUPPORTED {
        StructureState::Unsupported
    } else {
        StructureState::Failed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_invalid_rules_file_is_a_typed_failure() {
        let root =
            std::env::temp_dir().join(format!("fluid-structure-rules-{}", std::process::id()));
        fs::create_dir_all(root.join(".structure")).expect("dir");
        fs::write(root.join(RULES_FILE), "this is = not [valid").expect("rules");
        let model = model_factory::core::ModelBuilder::new().build();
        let Err(problem) = resolve(&root, &model) else {
            panic!("expected a failure");
        };
        assert_eq!(problem.code, "structure_rules_parse");
        assert_eq!(state_of(&problem), StructureState::Failed);
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn a_model_without_any_language_is_unsupported() {
        let root = std::env::temp_dir().join("fluid-structure-no-rules");
        let Err(problem) = resolve(&root, &model_factory::core::ModelBuilder::new().build()) else {
            panic!("expected a refusal");
        };
        assert_eq!(problem.code, LANGUAGE_UNSUPPORTED);
        assert_eq!(state_of(&problem), StructureState::Unsupported);
    }
}
