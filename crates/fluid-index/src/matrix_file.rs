//! Optional `.fluid/matrix.json` per repository (ADR-0033 decision 6, ADR-0004): layers are path
//! prefix rules, never per-symbol assignments. Missing files keep the default directory buckets;
//! an invalid file keeps them too and records a warning. Nothing here panics.

use std::{collections::BTreeSet, fs, path::Path};

use fluid_core::Project;
use serde::Deserialize;

const MAX_BYTES: u64 = 256 * 1024;

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub(crate) struct LayerRule {
    pub(crate) id: String,
    pub(crate) label: String,
    pub(crate) order: u32,
    pub(crate) paths: Vec<String>,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq, Eq)]
pub(crate) enum DomainBy {
    /// One domain per repository (the default buckets' behaviour).
    #[default]
    #[serde(rename = "repo")]
    Repo,
    /// The second path segment inside the repo: `crates/fluid-index/…` is `fluid-index`.
    #[serde(rename = "second-segment")]
    SecondSegment,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
struct DomainRule {
    #[serde(default)]
    by: DomainBy,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub(crate) struct MatrixFile {
    pub(crate) layers: Vec<LayerRule>,
    #[serde(default)]
    domains: DomainRule,
}

impl MatrixFile {
    pub(crate) fn parse(text: &str) -> Result<Self, String> {
        let file: Self = serde_json::from_str(text).map_err(|error| error.to_string())?;
        file.validate()?;
        Ok(file)
    }

    fn validate(&self) -> Result<(), String> {
        if self.layers.is_empty() {
            return Err("`layers` is empty".into());
        }
        let mut ids = BTreeSet::new();
        for layer in &self.layers {
            if layer.id.trim().is_empty() || layer.paths.is_empty() {
                return Err(format!(
                    "layer `{}` needs an id and at least one path",
                    layer.id
                ));
            }
            if layer.id == ROOT_LAYER || !ids.insert(layer.id.as_str()) {
                return Err(format!("layer id `{}` is reserved or duplicated", layer.id));
            }
            if layer
                .paths
                .iter()
                .any(|path| path.is_empty() || path.starts_with('/'))
            {
                return Err(format!(
                    "layer `{}` has an empty or absolute path",
                    layer.id
                ));
            }
        }
        Ok(())
    }

    /// Layer of a repo-relative path: the longest matching prefix wins, else `None` (root).
    pub(crate) fn layer_of(&self, relative: &str) -> Option<&LayerRule> {
        self.layers
            .iter()
            .flat_map(|layer| layer.paths.iter().map(move |path| (layer, path)))
            .filter(|(_, path)| matches_prefix(relative, path))
            .max_by_key(|(_, path)| path.len())
            .map(|(layer, _)| layer)
    }

    pub(crate) fn domain_of(&self, repo: &str, relative: &str) -> String {
        match self.domains.by {
            DomainBy::Repo => repo.to_string(),
            DomainBy::SecondSegment => {
                let mut segments = relative.split('/');
                match (segments.next(), segments.next(), segments.next()) {
                    (Some(_), Some(second), Some(_)) => second.to_string(),
                    _ => "root".to_string(),
                }
            }
        }
    }
}

/// Reserved id of the layer that receives files no rule matches.
pub(crate) const ROOT_LAYER: &str = "root";

fn matches_prefix(relative: &str, path: &str) -> bool {
    let bare = path.trim_end_matches('/');
    relative == bare
        || relative
            .strip_prefix(bare)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// Matrix files by repo key. Repos without a valid file are absent from the result.
pub(crate) fn load(project: &Project, warnings: &mut Vec<String>) -> Vec<(String, MatrixFile)> {
    let mut found = Vec::new();
    for repo in &project.repos {
        let path = Path::new(&project.workspace_root)
            .join(repo.local_path().unwrap_or("."))
            .join(".fluid/matrix.json");
        let Ok(metadata) = fs::metadata(&path) else {
            continue;
        };
        let outcome = if metadata.len() > MAX_BYTES {
            Err(format!("file is larger than {MAX_BYTES} bytes"))
        } else {
            fs::read_to_string(&path)
                .map_err(|error| error.to_string())
                .and_then(|text| MatrixFile::parse(&text))
        };
        match outcome {
            Ok(file) => found.push((repo.key.clone(), file)),
            Err(reason) => warnings.push(format!(
                "repo `{}`: .fluid/matrix.json ignored ({reason}); using directory buckets",
                repo.key
            )),
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{"layers":[
        {"id":"a","label":"A","order":0,"paths":["apps/"]},
        {"id":"b","label":"B","order":1,"paths":["apps/web/src/lib/"]}],
        "domains":{"by":"second-segment"}}"#;

    #[test]
    fn longest_prefix_wins_and_unmatched_is_root() {
        let file = MatrixFile::parse(SAMPLE).expect("valid");
        assert_eq!(
            file.layer_of("apps/web/src/lib/x.ts")
                .map(|l| l.id.as_str()),
            Some("b")
        );
        assert_eq!(
            file.layer_of("apps/web/src/x.ts").map(|l| l.id.as_str()),
            Some("a")
        );
        assert!(file.layer_of("appsx/y.ts").is_none());
        assert!(file.layer_of("docs/y.ts").is_none());
    }

    #[test]
    fn second_segment_domain_needs_a_directory_below_it() {
        let file = MatrixFile::parse(SAMPLE).expect("valid");
        assert_eq!(file.domain_of("r", "apps/web/src/x.ts"), "web");
        assert_eq!(file.domain_of("r", "scripts/x.mjs"), "root");
    }

    #[test]
    fn rejects_invalid_files() {
        for bad in [
            "{",
            r#"{"layers":[]}"#,
            r#"{"layers":[{"id":"x","label":"x","order":0,"paths":[]}]}"#,
            r#"{"layers":[{"id":"root","label":"x","order":0,"paths":["a/"]}]}"#,
            r#"{"layers":[{"id":"x","label":"x","order":0,"paths":["a/"]},{"id":"x","label":"y","order":1,"paths":["b/"]}]}"#,
        ] {
            assert!(MatrixFile::parse(bad).is_err(), "{bad}");
        }
    }
}
