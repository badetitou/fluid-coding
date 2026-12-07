//! Applying ledger operations and deriving the per-rule rate and probation.

use std::collections::BTreeMap;

use super::{
    FeedbackEntry, LedgerOp, LedgerRequest, LedgerResponse, MAX_LEDGER_ENTRIES,
    PROBATION_MIN_VERDICTS, PROBATION_NOT_USEFUL_PERCENT, Probation, RuleFeedback, StoredLedger,
    Verdict,
};

/// An operation the ledger refuses.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LedgerOpError {
    #[error("`{0}` must not be empty")]
    Empty(&'static str),
    #[error("`{0}` is longer than {1} characters")]
    TooLong(&'static str, usize),
    #[error("the ledger holds at most {0} verdicts")]
    TooMany(usize),
}

const MAX_FIELD: usize = 300;

fn check(name: &'static str, value: &str) -> Result<(), LedgerOpError> {
    if value.trim().is_empty() {
        return Err(LedgerOpError::Empty(name));
    }
    if value.chars().count() > MAX_FIELD {
        return Err(LedgerOpError::TooLong(name, MAX_FIELD));
    }
    Ok(())
}

/// Applies the ops in order; the revision rises by one when any op is given. All ops are checked
/// before any is applied, so a refused request changes nothing.
pub fn apply_ledger_ops(
    ledger: &mut StoredLedger,
    request: &LedgerRequest,
    at: &str,
) -> Result<(), LedgerOpError> {
    for op in &request.ops {
        match op {
            LedgerOp::Record {
                finding_id,
                rule,
                repeat_key,
                ..
            } => {
                check("findingId", finding_id)?;
                check("rule", rule)?;
                check("repeatKey", repeat_key)?;
            }
            LedgerOp::Clear { finding_id } => check("findingId", finding_id)?,
            LedgerOp::ClearRule { rule } => check("rule", rule)?,
            LedgerOp::SetBlindFirst { .. } => {}
        }
    }
    let mut next = ledger.clone();
    for op in &request.ops {
        match op {
            LedgerOp::Record {
                finding_id,
                rule,
                repeat_key,
                verdict,
            } => {
                next.entries.insert(
                    finding_id.clone(),
                    FeedbackEntry {
                        finding_id: finding_id.clone(),
                        rule: rule.clone(),
                        repeat_key: repeat_key.clone(),
                        verdict: *verdict,
                        at: at.to_string(),
                    },
                );
            }
            LedgerOp::Clear { finding_id } => {
                next.entries.remove(finding_id);
            }
            LedgerOp::ClearRule { rule } => next.entries.retain(|_, entry| entry.rule != *rule),
            LedgerOp::SetBlindFirst { on } => next.blind_first = *on,
        }
    }
    if next.entries.len() > MAX_LEDGER_ENTRIES {
        return Err(LedgerOpError::TooMany(MAX_LEDGER_ENTRIES));
    }
    if !request.ops.is_empty() {
        next.revision += 1;
    }
    *ledger = next;
    Ok(())
}

/// Rate and probation of one rule from its verdict counts. Probation needs
/// [`PROBATION_MIN_VERDICTS`] verdicts and a not-useful share of [`PROBATION_NOT_USEFUL_PERCENT`] or more.
pub fn rule_feedback(rule: &str, useful: u32, not_useful: u32, not_a_problem: u32) -> RuleFeedback {
    let total = useful + not_useful + not_a_problem;
    let rate = if total == 0 {
        0.0
    } else {
        f64::from(not_useful) / f64::from(total)
    };
    let on_probation = total >= PROBATION_MIN_VERDICTS
        && u64::from(not_useful) * 100
            >= u64::from(total) * u64::from(PROBATION_NOT_USEFUL_PERCENT);
    RuleFeedback {
        rule: rule.to_string(),
        useful,
        not_useful,
        not_a_problem,
        total,
        not_useful_rate: rate,
        probation: if on_probation {
            Probation::Probation
        } else {
            Probation::Active
        },
        reason: on_probation.then(|| {
            format!(
                "{not_useful} of {total} verdicts on this rule were \"not useful\" (probation from \
                 {PROBATION_NOT_USEFUL_PERCENT}% over at least {PROBATION_MIN_VERDICTS} verdicts)"
            )
        }),
    }
}

/// Feedback of every rule that has a verdict, sorted by rule id.
pub fn ledger_rules(ledger: &StoredLedger) -> Vec<RuleFeedback> {
    let mut counts: BTreeMap<&str, [u32; 3]> = BTreeMap::new();
    for entry in ledger.entries.values() {
        let slot = counts.entry(entry.rule.as_str()).or_default();
        match entry.verdict {
            Verdict::Useful => slot[0] += 1,
            Verdict::NotUseful => slot[1] += 1,
            Verdict::NotAProblem => slot[2] += 1,
        }
    }
    counts
        .into_iter()
        .map(|(rule, [u, n, p])| rule_feedback(rule, u, n, p))
        .collect()
}

pub fn build_ledger_response(ledger: &StoredLedger, recovered: bool) -> LedgerResponse {
    LedgerResponse {
        version: ledger.version,
        revision: ledger.revision,
        recovered,
        blind_first: ledger.blind_first,
        rules: ledger_rules(ledger),
        entries: ledger.entries.values().cloned().collect(),
    }
}
