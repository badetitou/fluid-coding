//! Model's `model.refactor/1` report, read into fluid's own types (ADR-0086).
//!
//! This is the one place that knows Model's schema string: it checks it and maps it to fluid's integer
//! `version` convention (`/1` is version 1). Anything else is an error, never a guess. The rest of
//! fluid sees [`Refactorings`] only.

use std::collections::BTreeMap;

use fluid_core::plugins::result_shapes::Confidence;
use model_factory::Model;
use serde::Deserialize;

/// Model's schema string this adapter reads, and the fluid `version` it maps to.
pub const SCHEMA: &str = "model.refactor/1";
pub const VERSION: u32 = 1;

#[derive(Debug, thiserror::Error)]
pub enum RefactorError {
    #[error("the refactoring profiles could not be loaded: {0}")]
    Profiles(String),
    #[error("unsupported refactoring report schema `{0}` (this build reads `{SCHEMA}`)")]
    Schema(String),
    #[error("the refactoring report could not be read: {0}")]
    Report(String),
}

/// What Model said about `base -> head`, in fluid's words.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Refactorings {
    pub version: u32,
    pub scope: String,
    /// Steps listed and found (`steps.shown`, `steps.total`).
    pub shown: u32,
    pub total: u32,
    pub steps: Vec<Step>,
    /// Lines fully explained by `exact` steps, per file and side (0-based, inclusive).
    pub spans: BTreeMap<String, Spans>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
pub struct Spans {
    #[serde(default)]
    pub before: Vec<(u32, u32)>,
    #[serde(default)]
    pub after: Vec<(u32, u32)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub id: String,
    pub ops: Vec<String>,
    pub confidence: Confidence,
    pub approximate: bool,
    pub source: Option<Role>,
    pub target: Option<Role>,
    pub evidence: Vec<Evidence>,
    pub preserves: Preserves,
    pub behaviour_reason: Option<String>,
}

/// `unknown` is the default and renders as nothing (ADR-0086); there is no "safe".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preserves {
    True,
    False,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Role {
    pub key: String,
    pub file: Option<String>,
    /// 0-based `[start_line, start_col, end_line, end_col]`.
    pub range: Option<[u32; 4]>,
    /// Entity name, read from the model of the role's side.
    pub name: Option<String>,
}

impl Role {
    /// Inclusive 0-based line range, as Model computes its spans (an end at column 0 stops the line before).
    pub fn lines(&self) -> Option<(u32, u32)> {
        let [start, _, end, end_col] = self.range?;
        Some((
            start,
            if end_col == 0 && end > start {
                end - 1
            } else {
                end
            },
        ))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Evidence {
    pub kind: String,
    pub shown: Option<u32>,
    pub total: Option<u32>,
    pub value: Option<f64>,
}

#[derive(Deserialize)]
struct Doc {
    schema: String,
    #[serde(default)]
    scope: String,
    steps: Counted,
    #[serde(default)]
    spans: BTreeMap<String, Spans>,
}

#[derive(Deserialize)]
struct Counted {
    shown: u32,
    total: u32,
    #[serde(default)]
    items: Vec<StepDoc>,
}

#[derive(Deserialize)]
struct StepDoc {
    id: String,
    op: Vec<String>,
    confidence: String,
    #[serde(default)]
    approximate: bool,
    #[serde(default)]
    roles: BTreeMap<String, serde_json::Value>,
    #[serde(default)]
    evidence: Vec<EvidenceDoc>,
    #[serde(default)]
    preserves_behaviour: String,
    #[serde(default)]
    behaviour_reason: Option<String>,
}

#[derive(Deserialize)]
struct EvidenceDoc {
    kind: String,
    shown: Option<u32>,
    total: Option<u32>,
    value: Option<f64>,
}

/// `move-file` steps that are `exact` and not approximate, as (old path, new path). Anything less
/// certain is not a move a review mark may follow.
pub fn exact_file_moves(found: &Refactorings) -> Vec<fluid_core::FileMove> {
    found
        .steps
        .iter()
        .filter(|step| step.confidence == Confidence::Exact && !step.approximate)
        .filter(|step| step.ops.iter().any(|op| op == "move-file"))
        .filter_map(|step| {
            let from = step.source.as_ref()?.file.clone()?;
            let to = step.target.as_ref()?.file.clone()?;
            (from != to).then_some(fluid_core::FileMove { from, to })
        })
        .collect()
}

/// Detects the refactorings that explain `base -> head`. Both models must have been built with body
/// fingerprints, or Model folds no span (it says so in its `limits`).
pub fn detect(base: &Model, head: &Model) -> Result<Refactorings, RefactorError> {
    let sources: Vec<&str> = model_factory::refactor_profiles()
        .into_iter()
        .map(|(_, json)| json)
        .collect();
    let profiles = model_refactor::Profiles::from_json_strs(&sources)
        .map_err(|error| RefactorError::Profiles(error.to_string()))?;
    let report = model_refactor::Engine::new(profiles).run(base, head);
    read(&report.to_json(0), base, head)
}

/// Reads a `model.refactor/1` document. Entity names come from the model of the role's side.
pub fn read(
    document: &serde_json::Value,
    base: &Model,
    head: &Model,
) -> Result<Refactorings, RefactorError> {
    let doc: Doc = serde_json::from_value(document.clone())
        .map_err(|error| RefactorError::Report(error.to_string()))?;
    if doc.schema != SCHEMA {
        return Err(RefactorError::Schema(doc.schema));
    }
    let steps = doc
        .steps
        .items
        .iter()
        .filter_map(|step| to_step(step, base, head))
        .collect();
    Ok(Refactorings {
        version: VERSION,
        scope: doc.scope,
        shown: doc.steps.shown,
        total: doc.steps.total,
        steps,
        spans: doc.spans,
    })
}

fn to_step(doc: &StepDoc, base: &Model, head: &Model) -> Option<Step> {
    let confidence = match doc.confidence.as_str() {
        "exact" => Confidence::Exact,
        "likely" => Confidence::Likely,
        "low" => Confidence::Low,
        other => {
            tracing::warn!(step = %doc.id, confidence = other, "refactoring step with an unknown confidence skipped");
            return None;
        }
    };
    Some(Step {
        id: doc.id.clone(),
        ops: doc.op.clone(),
        // `approximate: true` forbids `exact` (ADR-0066): never trust a report that says both.
        confidence: if doc.approximate && confidence == Confidence::Exact {
            Confidence::Likely
        } else {
            confidence
        },
        approximate: doc.approximate,
        source: role(doc.roles.get("source"), base),
        target: role(doc.roles.get("target"), head),
        evidence: doc
            .evidence
            .iter()
            .map(|e| Evidence {
                kind: e.kind.clone(),
                shown: e.shown,
                total: e.total,
                value: e.value,
            })
            .collect(),
        preserves: match doc.preserves_behaviour.as_str() {
            "true" => Preserves::True,
            "false" => Preserves::False,
            _ => Preserves::Unknown,
        },
        behaviour_reason: doc.behaviour_reason.clone(),
    })
}

fn role(value: Option<&serde_json::Value>, model: &Model) -> Option<Role> {
    let value = value?.as_object()?;
    let key = value.get("key")?.as_str()?.to_string();
    let range = value
        .get("range")
        .and_then(|r| serde_json::from_value::<[u32; 4]>(r.clone()).ok());
    Some(Role {
        file: value
            .get("file")
            .and_then(|f| f.as_str())
            .map(str::to_string),
        name: model.by_key(&key).map(|entity| entity.name().to_string()),
        key,
        range,
    })
}
