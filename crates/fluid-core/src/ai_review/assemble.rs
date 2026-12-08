//! From what the model wrote to the `findings` answer (#319): the taxonomy, grounding in the diff,
//! deduplication, stable ids, ordering, the cap, and the counts that say what was dropped. This is where
//! "the model said so" stops being enough: none of it is in the prompt, so none of it can be talked out of.

use std::collections::{BTreeMap, BTreeSet};

use super::{
    AiReviewBudget, DiffIndex, RawFinding, Selection, clean_path, lookup_rule, parse::Parsed,
};
use crate::{
    FileDiff,
    plugins::result_shapes::{
        Annotation, AnnotationKind, AnnotationSide, Confidence, Finding, FindingState,
        FindingsDropped, PluginFindings, RuleCount,
    },
    text::stable_hash,
};

/// Source id on every finding of this producer (shown on hover).
pub const SOURCE: &str = "ai-review";
/// Longest message kept, in characters (the contract's limit for one finding).
pub const MESSAGE_CHARS: usize = 300;
/// Longest chip label, in characters (`labelChars` of ADR-0066); the full message is the detail.
const LABEL_CHARS: usize = 80;

/// Everything the answer is checked against.
pub struct AssembleInput<'a> {
    /// The whole change set, not only what was sent: the agent may read more than the diff text.
    pub files: &'a [FileDiff],
    pub selection: &'a Selection,
    pub budget: &'a AiReviewBudget,
    /// Not-useful rate per rule id from the Finding Ledger; a rule without verdicts is absent (rate 0).
    pub rule_rates: &'a BTreeMap<String, f64>,
}

/// Invisible format characters (Unicode `Cf`) that can reorder or hide text on screen: bidi controls,
/// zero-width spaces and joiners, the byte order mark, soft hyphen, invisible operators.
fn is_format(c: char) -> bool {
    matches!(
        c,
        '\u{00AD}'
            | '\u{061C}'
            | '\u{180E}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}'
            | '\u{FEFF}'
            | '\u{FFF9}'..='\u{FFFB}'
            | '\u{E0001}'
            | '\u{E0020}'..='\u{E007F}'
    )
}

/// Format characters are removed, control characters become spaces, runs of white space one space, the
/// text at most [`MESSAGE_CHARS`]. What the model wrote is shown to a reviewer: it must not be able to
/// hide or reorder part of it.
fn clean_message(raw: &str) -> String {
    let visible: String = raw.chars().filter(|c| !is_format(*c)).collect();
    let words: Vec<&str> = visible
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|word| !word.is_empty())
        .collect();
    let text = words.join(" ");
    if text.chars().count() <= MESSAGE_CHARS {
        return text;
    }
    let cut: String = text.chars().take(MESSAGE_CHARS - 1).collect();
    format!("{}…", cut.trim_end())
}

/// What makes two messages "the same problem": letters and digits, lower-cased, one space apart.
fn normalise(message: &str) -> String {
    let kept: String = message
        .chars()
        .map(|c| {
            if c.is_alphanumeric() {
                c.to_lowercase().collect()
            } else {
                " ".to_string()
            }
        })
        .collect();
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn label(message: &str) -> String {
    if message.chars().count() <= LABEL_CHARS {
        return message.to_string();
    }
    let cut: String = message.chars().take(LABEL_CHARS - 1).collect();
    format!("{}…", cut.trim_end())
}

fn side_of(raw: Option<&str>) -> Option<AnnotationSide> {
    match raw.map(|side| side.trim().to_ascii_lowercase()).as_deref() {
        None | Some("new") => Some(AnnotationSide::New),
        Some("old") => Some(AnnotationSide::Old),
        Some(_) => None,
    }
}

/// The model's own confidence is a hint, never evidence: it can lift a finding to `likely`, not `exact`.
fn confidence_of(raw: Option<&str>) -> Confidence {
    match raw.map(|c| c.trim().to_ascii_lowercase()).as_deref() {
        Some("high") => Confidence::Likely,
        _ => Confidence::Low,
    }
}

fn confidence_rank(confidence: Confidence) -> u8 {
    match confidence {
        Confidence::Exact => 0,
        Confidence::Likely => 1,
        Confidence::Low => 2,
    }
}

fn side_key(side: AnnotationSide) -> &'static str {
    match side {
        AnnotationSide::New => "new",
        AnnotationSide::Old => "old",
    }
}

/// One checked finding, or why not: `Err(true)` is an unknown rule, `Err(false)` is ungrounded.
fn check(raw: &RawFinding, index: &DiffIndex) -> Result<(Finding, String), bool> {
    let (rule, summary) = lookup_rule(&raw.rule).ok_or(true)?;
    let side = side_of(raw.side.as_deref()).ok_or(false)?;
    let path = clean_path(&raw.path);
    if !index.holds(&path, side, raw.line) {
        return Err(false);
    }
    let message = clean_message(&raw.message);
    let norm = normalise(&message);
    let key = format!("{rule}\0{path}\0{}\0{}\0{norm}", side_key(side), raw.line);
    let short = label(&message);
    let finding = Finding {
        annotation: Annotation {
            id: format!("{SOURCE}:{:016x}", stable_hash(&key)),
            path,
            side,
            line: raw.line,
            end_line: None,
            kind: AnnotationKind::Chip,
            detail: (short != message).then(|| message.clone()),
            label: short,
            fold_reason: None,
            confidence: confidence_of(raw.confidence.as_deref()),
            approximate: false,
            source: SOURCE.into(),
        },
        repeat_key: format!("{rule}:{:016x}", stable_hash(&format!("{rule}\0{norm}"))),
        rule_summary: summary.into(),
        rule,
        state: FindingState::Unverified,
    };
    Ok((finding, key))
}

fn scope(input: &AssembleInput, shown: usize, total: usize, dropped: &FindingsDropped) -> String {
    let (sent, readable) = (input.selection.sent_files, input.selection.readable_files);
    let files = if sent == readable {
        format!("{sent} changed files")
    } else {
        format!("{sent} of {readable} changed files (the rest did not fit the budget)")
    };
    let secret = match input.selection.secret_left_out {
        0 => String::new(),
        1 => " 1 secret-looking file left out.".to_string(),
        n => format!(" {n} secret-looking files left out."),
    };
    format!(
        "AI review of {files}:{secret} {shown} of {total} findings listed. Dropped: {} ungrounded, {} unknown rule, \
         {} duplicates, {} malformed. A model's reading of the diff: not exhaustive, not a proof.",
        dropped.ungrounded, dropped.unknown_rule, dropped.duplicates, dropped.malformed
    )
}

/// The answer: checked findings in the order to read them, with `shown` of `total` and what was dropped.
pub fn assemble(parsed: Parsed, input: &AssembleInput) -> PluginFindings {
    let index = DiffIndex::new(input.files);
    let mut dropped = FindingsDropped {
        malformed: parsed.malformed,
        ..FindingsDropped::default()
    };
    let (mut kept, mut seen) = (Vec::new(), BTreeSet::new());
    for raw in &parsed.items {
        match check(raw, &index) {
            Err(true) => dropped.unknown_rule += 1,
            Err(false) => dropped.ungrounded += 1,
            Ok((finding, _)) if finding.annotation.label.is_empty() => dropped.malformed += 1,
            Ok((finding, key)) => {
                if seen.insert(key) {
                    kept.push(finding);
                } else {
                    dropped.duplicates += 1;
                }
            }
        }
    }
    let rate = |finding: &Finding| input.rule_rates.get(&finding.rule).copied().unwrap_or(0.0);
    kept.sort_by(|a, b| {
        rate(a)
            .total_cmp(&rate(b))
            .then(
                confidence_rank(a.annotation.confidence)
                    .cmp(&confidence_rank(b.annotation.confidence)),
            )
            .then(
                index
                    .order(&a.annotation.path)
                    .cmp(&index.order(&b.annotation.path)),
            )
            .then(a.annotation.line.cmp(&b.annotation.line))
            .then(a.annotation.id.cmp(&b.annotation.id))
    });
    let total = kept.len();
    let mut totals: BTreeMap<String, u32> = BTreeMap::new();
    for finding in &kept {
        *totals.entry(finding.rule.clone()).or_default() += 1;
    }
    kept.truncate(input.budget.max_findings as usize);
    let mut shown: BTreeMap<&str, u32> = BTreeMap::new();
    for finding in &kept {
        *shown.entry(finding.rule.as_str()).or_default() += 1;
    }
    let rules = totals
        .iter()
        .map(|(rule, total)| RuleCount {
            rule: rule.clone(),
            shown: shown.get(rule.as_str()).copied().unwrap_or(0),
            total: *total,
        })
        .collect();
    PluginFindings {
        view: "findings".into(),
        scope: scope(input, kept.len(), total, &dropped),
        shown: kept.len() as u32,
        total: total as u32,
        findings: kept,
        rules,
        dropped: Some(dropped),
    }
}

#[cfg(test)]
#[path = "assemble_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "assemble_order_tests.rs"]
mod order_tests;
