//! What of the change the agent gets (#319): the changed files, ranked by review state then size, cut by
//! the budget (files, bytes), rendered as one text with line numbers the answer can refer to.

use super::{AiReviewBudget, AiReviewError, secret::is_secret_path};
use crate::{DiffLineKind, DiffStatus, FileDiff, ReviewState, ReviewStatus};

/// The diff text to send and what was left out, so the answer can say "N of M files".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    /// Every sent file, rendered; see [`render_file`].
    pub text: String,
    pub sent_files: u32,
    /// Changed files that have lines the agent could read (renames without edits and binaries have none).
    pub readable_files: u32,
    /// Changed files that look like secrets (`.env*`, keys, credentials) and are never sent; not in `readable_files`.
    pub secret_left_out: u32,
    /// Paths sent, in the order sent.
    pub sent_paths: Vec<String>,
}

/// Lower is looked at first: what the reviewer has not seen comes before what they have.
fn review_rank(review: Option<&ReviewState>, path: &str) -> u8 {
    let status = review.and_then(|state| {
        state
            .files
            .iter()
            .find(|file| file.path == path)
            .map(|file| file.status)
    });
    match status {
        None | Some(ReviewStatus::Unviewed | ReviewStatus::Changed) => 0,
        Some(ReviewStatus::Skimmed) => 1,
        Some(ReviewStatus::Viewed) => 2,
    }
}

/// One file as the agent reads it. Added and context lines carry their NEW line number, removed lines
/// their OLD one, so a finding can name a line without counting.
pub fn render_file(file: &FileDiff) -> String {
    let status = match file.status {
        DiffStatus::Added => "added",
        DiffStatus::Modified => "modified",
        DiffStatus::Deleted => "deleted",
    };
    let mut out = format!("=== {} ({status}) ===\n", file.path);
    for line in &file.lines {
        match (line.kind, line.old, line.new) {
            (DiffLineKind::Hunk, ..) => out.push_str(&line.text),
            (DiffLineKind::Add, _, Some(new)) => out.push_str(&format!("+{new}: {}", line.text)),
            (DiffLineKind::Del, Some(old), _) => out.push_str(&format!("-{old}: {}", line.text)),
            (DiffLineKind::Ctx, _, Some(new)) => out.push_str(&format!(" {new}: {}", line.text)),
            _ => continue,
        }
        out.push('\n');
    }
    out
}

/// Picks the files to send. Smaller files first within a review rank: more of the change fits the budget.
pub fn select_diff(
    files: &[FileDiff],
    review: Option<&ReviewState>,
    budget: &AiReviewBudget,
) -> Result<Selection, AiReviewError> {
    let with_lines = || files.iter().filter(|file| !file.lines.is_empty());
    let secret_left_out = with_lines()
        .filter(|file| is_secret_path(&file.path))
        .count() as u32;
    let mut readable: Vec<&FileDiff> = with_lines()
        .filter(|file| !is_secret_path(&file.path))
        .collect();
    if readable.is_empty() {
        return Err(AiReviewError::NoChanges);
    }
    let readable_files = readable.len() as u32;
    let size = |file: &FileDiff| file.additions + file.deletions;
    readable.sort_by_key(|file| {
        (
            review_rank(review, &file.path),
            size(file),
            file.path.clone(),
        )
    });
    let (mut text, mut sent_paths) = (String::new(), Vec::new());
    let mut smallest: Option<usize> = None;
    let limit = budget.max_diff_bytes as usize;
    for file in readable {
        if sent_paths.len() >= budget.max_files as usize {
            break;
        }
        let rendered = render_file(file);
        smallest = Some(smallest.map_or(rendered.len(), |s| s.min(rendered.len())));
        if text.len() + rendered.len() > limit {
            continue;
        }
        text.push_str(&rendered);
        sent_paths.push(file.path.clone());
    }
    if sent_paths.is_empty() {
        return Err(AiReviewError::BudgetExceeded(format!(
            "The smallest changed file is {} bytes of diff, over the budget of {limit} bytes. \
             Raise `settings.aiReview.maxDiffBytes` in the project config or review a smaller change.",
            smallest.unwrap_or(0)
        )));
    }
    Ok(Selection {
        sent_files: sent_paths.len() as u32,
        readable_files,
        secret_left_out,
        text,
        sent_paths,
    })
}

#[cfg(test)]
#[path = "select_tests.rs"]
mod tests;
