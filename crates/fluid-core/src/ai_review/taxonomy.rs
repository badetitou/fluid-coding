//! The closed rule taxonomy of the AI review (#319). A rule id is stable: it keys the Finding Ledger's
//! per-rule feedback, so renaming one forgets what the reviewer taught. The model may use only these
//! names; anything else is dropped as an unknown rule.

/// Prefix of every rule id on the wire: `<producer>.<name>` (ADR-0066).
pub const RULE_PREFIX: &str = "ai-review.";

/// `(name, one-line summary)`; the summary is at most 120 characters and is shown with every finding.
pub const RULES: [(&str, &str); 7] = [
    (
        "correctness",
        "The code does not do what it appears meant to do",
    ),
    (
        "error-handling",
        "A failure is ignored, swallowed or reported without context",
    ),
    ("concurrency", "A race, deadlock or unsafe shared state"),
    (
        "security",
        "Untrusted input, secrets or permissions are mishandled",
    ),
    (
        "api-contract",
        "A public signature or wire shape changes without its callers or docs",
    ),
    (
        "tests-missing",
        "Changed behaviour has no test that would catch a regression",
    ),
    (
        "naming-clarity",
        "A name or structure hides what the code does",
    ),
];

/// The rule a model wrote (`correctness` or `ai-review.correctness`, any case): its wire id and summary.
pub fn lookup_rule(raw: &str) -> Option<(String, &'static str)> {
    let raw = raw.trim().to_ascii_lowercase();
    let name = raw.strip_prefix(RULE_PREFIX).unwrap_or(&raw);
    RULES
        .iter()
        .find(|(rule, _)| *rule == name)
        .map(|(rule, summary)| (format!("{RULE_PREFIX}{rule}"), *summary))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_with_or_without_the_prefix_maps_to_one_wire_id() {
        let (id, _) = lookup_rule("  Correctness ").expect("rule");
        assert_eq!(id, "ai-review.correctness");
        assert_eq!(
            lookup_rule("ai-review.security").expect("rule").0,
            "ai-review.security"
        );
    }

    #[test]
    fn anything_outside_the_taxonomy_is_unknown() {
        for raw in ["style", "", "ai-review.", "ai-review.style", "correctness2"] {
            assert!(lookup_rule(raw).is_none(), "{raw}");
        }
    }

    #[test]
    fn summaries_fit_the_contract() {
        for (_, summary) in RULES {
            assert!(summary.chars().count() <= 120);
        }
    }
}
