//! Checks the server can state from its own facts: indexer warnings and tag proposals. These are
//! not a linter run; each check names the fact it reads.

use crate::{CheckResult, CheckStatus};

pub struct CheckFacts<'a> {
    pub index_warnings: &'a [String],
    pub proposed_tags: usize,
}

pub fn derive_checks(facts: &CheckFacts<'_>) -> Vec<CheckResult> {
    let index = if facts.index_warnings.is_empty() {
        CheckResult {
            id: "index".into(),
            label: "index".into(),
            status: CheckStatus::Pass,
            message: Some("the indexer reported no warnings".into()),
            evidence: Vec::new(),
        }
    } else {
        CheckResult {
            id: "index".into(),
            label: "index".into(),
            status: CheckStatus::Warn,
            message: Some(format!("{} indexer warnings", facts.index_warnings.len())),
            evidence: facts.index_warnings.iter().take(3).cloned().collect(),
        }
    };
    let tags = if facts.proposed_tags == 0 {
        CheckResult {
            id: "tags".into(),
            label: "tags".into(),
            status: CheckStatus::Pass,
            message: Some("no tag proposals waiting".into()),
            evidence: Vec::new(),
        }
    } else {
        CheckResult {
            id: "tags".into(),
            label: "tags".into(),
            status: CheckStatus::Warn,
            message: Some(format!(
                "{} proposed tags await review",
                facts.proposed_tags
            )),
            evidence: Vec::new(),
        }
    };
    vec![index, tags]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warns_on_indexer_warnings_and_lists_at_most_three() {
        let warnings: Vec<String> = (0..5).map(|i| format!("w{i}")).collect();
        let checks = derive_checks(&CheckFacts {
            index_warnings: &warnings,
            proposed_tags: 0,
        });
        assert_eq!(checks[0].status, CheckStatus::Warn);
        assert_eq!(checks[0].message.as_deref(), Some("5 indexer warnings"));
        assert_eq!(checks[0].evidence.len(), 3);
        assert_eq!(checks[1].status, CheckStatus::Pass);
    }

    #[test]
    fn passes_when_nothing_is_wrong() {
        let checks = derive_checks(&CheckFacts {
            index_warnings: &[],
            proposed_tags: 0,
        });
        assert!(checks.iter().all(|check| check.status == CheckStatus::Pass));
    }

    #[test]
    fn warns_when_tag_proposals_wait() {
        let checks = derive_checks(&CheckFacts {
            index_warnings: &[],
            proposed_tags: 2,
        });
        assert_eq!(checks[1].status, CheckStatus::Warn);
        assert_eq!(
            checks[1].message.as_deref(),
            Some("2 proposed tags await review")
        );
    }
}
