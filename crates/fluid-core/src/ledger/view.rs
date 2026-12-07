//! The ledger view of a `findings` answer: blind first, repeat-key dismissal, probation and the cut
//! to the top findings per rule. Every finding ends up listed, counted or reported as withheld.

use std::collections::{BTreeMap, BTreeSet};

use super::{
    COLLAPSED_SAMPLE, DismissedKey, FINDINGS_PER_RULE, LedgerFindings, LedgerRuleView, Probation,
    StoredLedger, Verdict, WithheldFile, ledger_rules, rule_feedback,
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

/// Repeat keys the reviewer dismissed, per `(rule, repeatKey)`: the newest dismissal must be newer than
/// the newest `useful` verdict on the same pair (a tie keeps the finding visible). Maps the pair to the
/// ids of the dismissing verdicts, so the UI can undo them.
fn dismissed_pairs(ledger: &StoredLedger) -> BTreeMap<(&str, &str), Vec<&str>> {
    struct Seen<'a> {
        ids: Vec<&'a str>,
        newest_dismissal: &'a str,
        newest_useful: &'a str,
    }
    let mut seen: BTreeMap<(&str, &str), Seen> = BTreeMap::new();
    for entry in ledger.entries.values() {
        let slot = seen
            .entry((entry.rule.as_str(), entry.repeat_key.as_str()))
            .or_insert(Seen {
                ids: Vec::new(),
                newest_dismissal: "",
                newest_useful: "",
            });
        let at = entry.at.as_str();
        if entry.verdict == Verdict::Useful {
            slot.newest_useful = slot.newest_useful.max(at);
        } else {
            slot.ids.push(entry.finding_id.as_str());
            slot.newest_dismissal = slot.newest_dismissal.max(at);
        }
    }
    seen.into_iter()
        .filter(|(_, slot)| !slot.ids.is_empty() && slot.newest_dismissal > slot.newest_useful)
        .map(|(pair, slot)| (pair, slot.ids))
        .collect()
}

pub fn ledger_view(
    answer: &PluginFindings,
    ledger: &StoredLedger,
    review: Option<&ReviewState>,
) -> LedgerFindings {
    let marked = marked_paths(review);
    let dismissed_pairs = dismissed_pairs(ledger);

    let mut produced: BTreeMap<&str, usize> = BTreeMap::new();
    let mut withheld: BTreeMap<&str, u32> = BTreeMap::new();
    let mut dismissed = 0u32;
    let mut dismissed_hits: BTreeMap<(&str, &str), u32> = BTreeMap::new();
    let mut by_rule: BTreeMap<&str, Vec<&Finding>> = BTreeMap::new();
    for finding in &answer.findings {
        let (rule, key) = (finding.rule.as_str(), finding.repeat_key.as_str());
        *produced.entry(rule).or_default() += 1;
        let path = finding.annotation.path.as_str();
        if ledger.blind_first && !marked.contains(path) {
            *withheld.entry(path).or_default() += 1;
        } else if dismissed_pairs.contains_key(&(rule, key)) {
            dismissed += 1;
            *dismissed_hits.entry((rule, key)).or_default() += 1;
        } else {
            by_rule.entry(rule).or_default().push(finding);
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
        // Findings the producer already cut stay counted: "N of M" never understates M.
        let producer_total = answer
            .rules
            .iter()
            .find(|count| count.rule == *rule)
            .map_or(0, |count| count.total as usize);
        let in_answer = produced.get(rule).copied().unwrap_or(0);
        let cut_by_producer = producer_total.saturating_sub(in_answer);
        rules.push(LedgerRuleView {
            count: RuleCount {
                rule: (*rule).to_string(),
                shown: clamp(shown),
                total: clamp(findings.len() + cut_by_producer),
            },
            collapsed_reason: feedback.reason.clone().filter(|_| collapsed),
            sample: if collapsed {
                findings
                    .iter()
                    .take(COLLAPSED_SAMPLE)
                    .map(|finding| (*finding).clone())
                    .collect()
            } else {
                Vec::new()
            },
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
        dismissed_keys: dismissed_hits
            .into_iter()
            .map(|((rule, key), count)| DismissedKey {
                rule: rule.to_string(),
                repeat_key: key.to_string(),
                count,
                finding_ids: dismissed_pairs
                    .get(&(rule, key))
                    .map(|ids| ids.iter().map(|id| (*id).to_string()).collect())
                    .unwrap_or_default(),
            })
            .collect(),
    }
}
