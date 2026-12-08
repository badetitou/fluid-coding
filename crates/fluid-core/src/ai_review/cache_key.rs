//! What an AI review answer is cached under (#319), and the reviewer-state flag applied when it is served.
//! A result is reused only for the same change, the same prompt version and the same bounds: a new
//! commit, an edited line, a new prompt or a different budget is a new question.

use super::{AiReviewBudget, PROMPT_VERSION};
use crate::{
    DiffLineKind, FileDiff, ReviewState, ReviewStatus, plugins::result_shapes::PluginFindings,
    sha256_hex,
};

/// A hash of the change itself: paths, statuses and every line with its kind and numbers.
pub fn diff_fingerprint(files: &[FileDiff]) -> String {
    let mut text = String::new();
    for file in files {
        text.push_str(&format!("F\0{}\0{:?}\n", file.path, file.status));
        for line in &file.lines {
            let kind = match line.kind {
                DiffLineKind::Hunk => 'H',
                DiffLineKind::Add => '+',
                DiffLineKind::Del => '-',
                DiffLineKind::Ctx => ' ',
            };
            text.push_str(&format!(
                "{kind}{:?}{:?}\0{}\n",
                line.old, line.new, line.text
            ));
        }
    }
    sha256_hex(text.as_bytes())
}

/// The cache key of one question: the change, the prompt version, the bounds, the project and the agent
/// as it runs (its id, command and model: a model change is a new question). The cache lives across
/// projects, so the same diff in two projects is two questions. What the key leaves out, an answer keeps
/// as computed: the order by the Finding Ledger and the `grounded` marks of that moment; "Run again" asks anew.
pub fn cache_key(
    files: &[FileDiff],
    budget: &AiReviewBudget,
    project: &str,
    agent: &str,
) -> String {
    format!(
        "v{PROMPT_VERSION}\0{}\0{}\0{}\0{}\0{project}\0{agent}",
        diff_fingerprint(files),
        budget.max_files,
        budget.max_diff_bytes,
        budget.max_findings,
    )
}

/// What the reviewer's mark says about a file the finding is on, added to the detail at serve time
/// (the answer is cached across marks, so the flag cannot be written when it is computed).
pub const VIEWED_NOTE: &str = "You already marked this file viewed.";

/// Flags the findings of files the reviewer already marked viewed; they are produced all the same.
pub fn flag_viewed(answer: &mut PluginFindings, review: Option<&ReviewState>) {
    let Some(review) = review else { return };
    for finding in &mut answer.findings {
        let viewed = review.files.iter().any(|file| {
            file.path == finding.annotation.path && file.status == ReviewStatus::Viewed
        });
        if viewed {
            let annotation = &mut finding.annotation;
            annotation.detail = Some(match annotation.detail.take() {
                Some(detail) => format!("{detail}\n{VIEWED_NOTE}"),
                None => format!("{}\n{VIEWED_NOTE}", annotation.label),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ReviewStateFile, ReviewTotals,
        ai_review::{
            AssembleInput, assemble, parse_answer, select_diff,
            test_support::{files, modified},
        },
    };

    #[test]
    fn the_key_changes_with_the_change_the_prompt_the_bounds_and_the_agent() {
        let budget = AiReviewBudget::default();
        let one = files(&[modified("src/a.rs")]);
        let edited = files(&[modified("src/a.rs").replace("new one", "new uno")]);
        let key = cache_key(&one, &budget, "/p", "claude");
        assert_eq!(
            key,
            cache_key(&one, &budget, "/p", "claude"),
            "same question, same key"
        );
        assert_ne!(key, cache_key(&edited, &budget, "/p", "claude"));
        assert_ne!(
            key,
            cache_key(&files(&[modified("src/b.rs")]), &budget, "/p", "claude")
        );
        assert_ne!(key, cache_key(&one, &budget, "/p", "codex"));
        assert_ne!(key, cache_key(&one, &budget, "/p", "claude\0--model\0opus"));
        assert_ne!(
            key,
            cache_key(&one, &budget, "/other", "claude"),
            "same diff, other project"
        );
        let smaller = AiReviewBudget {
            max_files: 1,
            ..budget
        };
        assert_ne!(key, cache_key(&one, &smaller, "/p", "claude"));
        assert!(key.starts_with(&format!("v{PROMPT_VERSION}\0")));
    }

    #[test]
    fn a_finding_on_a_viewed_file_is_kept_and_flagged() {
        let all = files(&[modified("src/a.rs"), modified("src/b.rs")]);
        let budget = AiReviewBudget::default();
        let selection = select_diff(&all, None, &budget).expect("selection");
        let item = |path: &str| {
            format!(r#"{{"rule":"correctness","path":"{path}","line":11,"message":"m"}}"#)
        };
        let answer = format!(
            r#"{{"findings":[{},{}]}}"#,
            item("src/a.rs"),
            item("src/b.rs")
        );
        let rates = Default::default();
        let input = AssembleInput {
            files: &all,
            selection: &selection,
            budget: &budget,
            rule_rates: &rates,
        };
        let mut found = assemble(parse_answer(&answer).expect("parsed"), &input);
        let review = ReviewState {
            revision: 1,
            totals: ReviewTotals::default(),
            files: vec![ReviewStateFile {
                path: "src/a.rs".into(),
                status: ReviewStatus::Viewed,
            }],
        };
        flag_viewed(&mut found, Some(&review));
        assert_eq!(found.shown, 2, "still produced");
        let detail = |path: &str| {
            found
                .findings
                .iter()
                .find(|f| f.annotation.path == path)
                .and_then(|f| f.annotation.detail.clone())
        };
        assert!(detail("src/a.rs").is_some_and(|d| d.contains(VIEWED_NOTE)));
        assert_eq!(detail("src/b.rs"), None);
    }
}
