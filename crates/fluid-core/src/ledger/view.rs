//! The ledger view of a `findings` answer: blind first, repeat-key dismissal, probation and the cut
//! to the top findings per rule. Every finding ends up listed, counted or reported as withheld.

use std::collections::{BTreeMap, BTreeSet};

use super::{
    FINDINGS_PER_RULE, LedgerFindings, LedgerRuleView, Probation, StoredLedger, Verdict,
    WithheldFile, ledger_rules, rule_feedback,
};
use crate::{
    ReviewState, ReviewStatus,
    plugins::result_shapes::{Finding, PluginFindings, RuleCount},
};

/// Paths the reviewer has marked viewed or skimmed. A file marked and changed since is not
/// counted: it has not been looked at in its current form.
fn marked_paths(review: Option<&ReviewState>) -> BTreeSet<&str> {
    review
        .map(|review| {
            review
                .files
                .iter()
                .filter(|file| matches!(file.status, ReviewStatus::Viewed | ReviewStatus::Skimmed))
                .map(|file| file.path.as_str())
                .collect()
        })
        .unwrap_or_default()
}

fn clamp(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}

pub fn ledger_view(
    answer: &PluginFindings,
    ledger: &StoredLedger,
    review: Option<&ReviewState>,
) -> LedgerFindings {
    let marked = marked_paths(review);
    let dismissed_keys: BTreeSet<&str> = ledger
        .entries
        .values()
        .filter(|entry| entry.verdict != Verdict::Useful)
        .map(|entry| entry.repeat_key.as_str())
        .collect();

    let mut withheld: BTreeMap<&str, u32> = BTreeMap::new();
    let mut dismissed = 0u32;
    let mut by_rule: BTreeMap<&str, Vec<&Finding>> = BTreeMap::new();
    for finding in &answer.findings {
        let path = finding.annotation.path.as_str();
        if ledger.blind_first && !marked.contains(path) {
            *withheld.entry(path).or_default() += 1;
        } else if dismissed_keys.contains(finding.repeat_key.as_str()) {
            dismissed += 1;
        } else {
            by_rule
                .entry(finding.rule.as_str())
                .or_default()
                .push(finding);
        }
    }

    let known = ledger_rules(ledger);
    let mut listed: Vec<&Finding> = Vec::new();
    let mut rules = Vec::new();
    for (rule, findings) in &by_rule {
        let feedback = known
            .iter()
            .find(|feedback| feedback.rule == *rule)
            .cloned()
            .unwrap_or_else(|| rule_feedback(rule, 0, 0, 0));
        let collapsed = feedback.probation == Probation::Probation;
        let shown = if collapsed {
            0
        } else {
            findings.len().min(FINDINGS_PER_RULE)
        };
        listed.extend(findings.iter().take(shown));
        rules.push(LedgerRuleView {
            count: RuleCount {
                rule: (*rule).to_string(),
                shown: clamp(shown),
                total: clamp(findings.len()),
            },
            collapsed_reason: feedback.reason.clone().filter(|_| collapsed),
            feedback,
        });
    }
    // Keep the producer's order (state, trust, path) for the listed findings.
    let order: BTreeMap<&str, usize> = answer
        .findings
        .iter()
        .enumerate()
        .map(|(index, finding)| (finding.annotation.id.as_str(), index))
        .collect();
    listed.sort_by_key(|finding| order.get(finding.annotation.id.as_str()).copied());

    LedgerFindings {
        scope: answer.scope.clone(),
        blind_first: ledger.blind_first,
        shown: clamp(listed.len()),
        total: rules.iter().map(|rule| rule.count.total).sum(),
        findings: listed.into_iter().cloned().collect(),
        rules,
        withheld: withheld
            .into_iter()
            .map(|(path, count)| WithheldFile {
                path: path.to_string(),
                count,
            })
            .collect(),
        dismissed,
    }
}
