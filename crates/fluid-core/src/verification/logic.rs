//! The rules of finding verification: which findings are considered, and what an outcome proves.

use std::collections::HashSet;

use super::types::*;
use crate::plugins::result_shapes::{FindingState, PluginFindings};

/// Why a request is refused before anything runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VerifyRequestError {
    TooManyFindings(usize),
    TooManyIds(usize),
    DuplicateFindingId(String),
    UnknownFindingId(String),
    NothingToVerify,
}

impl std::fmt::Display for VerifyRequestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooManyFindings(n) => {
                write!(f, "{n} findings; at most {MAX_VERIFY_FINDINGS} per request")
            }
            Self::TooManyIds(n) => write!(f, "{n} finding ids; at most {MAX_VERIFY_FINDINGS}"),
            Self::DuplicateFindingId(id) => write!(f, "finding id `{id}` appears twice"),
            Self::UnknownFindingId(id) => write!(f, "finding id `{id}` is not in the answer"),
            Self::NothingToVerify => f.write_str("no findings to verify"),
        }
    }
}

impl std::error::Error for VerifyRequestError {}

/// Indexes into `answer.findings` of the findings to consider, in the answer's order: the answer is
/// already ranked (state, rule trust, path), so the first ones are the highest ranked. With
/// `findingIds` only those are kept, still in the answer's order.
pub fn select_findings(request: &VerifyRequest) -> Result<Vec<usize>, VerifyRequestError> {
    let findings = &request.answer.findings;
    if findings.len() > MAX_VERIFY_FINDINGS {
        return Err(VerifyRequestError::TooManyFindings(findings.len()));
    }
    let mut seen = HashSet::new();
    for finding in findings {
        if !seen.insert(finding.annotation.id.as_str()) {
            return Err(VerifyRequestError::DuplicateFindingId(
                finding.annotation.id.clone(),
            ));
        }
    }
    let selected: Vec<usize> = match &request.finding_ids {
        None => (0..findings.len()).collect(),
        Some(ids) => {
            if ids.len() > MAX_VERIFY_FINDINGS {
                return Err(VerifyRequestError::TooManyIds(ids.len()));
            }
            if let Some(unknown) = ids.iter().find(|id| !seen.contains(id.as_str())) {
                return Err(VerifyRequestError::UnknownFindingId(unknown.clone()));
            }
            let wanted: HashSet<&str> = ids.iter().map(String::as_str).collect();
            (0..findings.len())
                .filter(|&index| wanted.contains(findings[index].annotation.id.as_str()))
                .collect()
        }
    };
    if selected.is_empty() {
        return Err(VerifyRequestError::NothingToVerify);
    }
    Ok(selected)
}

/// The scope line of a response.
pub fn scope_of(answer: &PluginFindings, considered: usize, budget: &VerifyBudget) -> String {
    format!(
        "{considered} of {} findings considered, at most {} tested ({}s each, {}s in all)",
        answer.findings.len(),
        budget.max_findings,
        budget.finding_timeout_secs,
        budget.total_timeout_secs
    )
}

/// What running the test command once came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TestRun {
    Passed,
    /// A non-zero exit that is not a launch failure: the test failed.
    Failed,
    Timeout,
    /// The command could not run at all.
    Infra(String),
    /// A non-zero exit whose output looks like a build, import or syntax error, not a failed
    /// assertion: the test never really ran, so it says nothing about the finding. Holds the pattern.
    Broken(String),
}

/// Output patterns of a test that did not build or load (compile, import, syntax), as opposed to one that
/// ran and failed. Best effort: a match demotes a failure to "not evidence", never the other way round.
const BROKEN_PATTERNS: &[&str] = &[
    "could not compile",
    "error[E",
    "SyntaxError",
    "IndentationError",
    "ModuleNotFoundError",
    "ImportError",
    "Cannot find module",
    "error TS",
    "cannot find symbol",
    "compilation failed",
    "COMPILATION ERROR",
    "syntax error",
    "undefined reference",
    "command not found",
    "No such file or directory",
    "ReferenceError",
];

/// The first build-failure pattern found in a test's output tail.
pub fn looks_broken(output: &str) -> Option<&'static str> {
    BROKEN_PATTERNS
        .iter()
        .find(|pattern| output.contains(**pattern))
        .copied()
}

/// An output tail made safe to show: control characters dropped, lines joined with ` | `, clipped.
pub fn sanitize_tail(text: &str, max_chars: usize) -> String {
    let joined = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" | ");
    let clean: String = joined
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let count = clean.chars().count();
    if count <= max_chars {
        return clean;
    }
    let tail: String = clean.chars().skip(count - max_chars).collect();
    format!("...{tail}")
}

/// Whether the finding's anchor resolves in the Model, with the fact or the reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Anchor {
    Resolved(String),
    Unresolved(String),
}

/// What the attempt produced: the only thing a state may rest on besides the anchor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Evidence {
    /// Nothing was tried (budget).
    NotAttempted(String),
    /// The attempt stopped on a typed error.
    Aborted(VerifyError),
    /// The agent produced no usable test.
    NoTest(String),
    /// The test ran on the branch and, when it failed there, on the base.
    Ran {
        branch: TestRun,
        base: Option<TestRun>,
        /// The test files that ran, for the reviewer to open.
        tests: Vec<String>,
        /// The end of the branch run's output, so a reviewer can audit the label.
        tail: String,
    },
}

/// The state of one finding. `verified` needs a test that fails on the branch and passes on the
/// base; `grounded` needs an anchor the Model resolves; the agent's own opinion is never an input.
pub fn conclude(id: &str, anchor: &Anchor, evidence: Evidence) -> FindingVerification {
    let (attempted, why, error, proven) = match evidence {
        Evidence::NotAttempted(reason) => (false, reason, None, false),
        Evidence::Aborted(error) => (true, error.message.clone(), Some(error), false),
        Evidence::NoTest(reason) => (true, reason, None, false),
        Evidence::Ran {
            branch,
            base,
            tests,
            tail,
        } => {
            let (attempted, why, error, proven) = run_outcome(branch, base);
            let tail = sanitize_tail(&tail, 300);
            let shown = if tail.is_empty() {
                String::new()
            } else {
                format!("; branch output: {tail}")
            };
            (
                attempted,
                format!("{why} (tests: {}{shown})", tests.join(", ")),
                error,
                proven,
            )
        }
    };
    let (state, note) = match (proven, anchor) {
        (true, Anchor::Resolved(note) | Anchor::Unresolved(note)) => (FindingState::Verified, note),
        (false, Anchor::Resolved(note)) => (FindingState::Grounded, note),
        (false, Anchor::Unresolved(note)) => (FindingState::Unverified, note),
    };
    FindingVerification {
        id: id.to_string(),
        state,
        reason: format!("{why}; {note}"),
        attempted,
        error,
    }
}

type Outcome = (bool, String, Option<VerifyError>, bool);

fn failure(code: VerifyErrorCode, message: String) -> Outcome {
    (
        true,
        message.clone(),
        Some(VerifyError::new(code, message)),
        false,
    )
}

fn not_proven(text: &str) -> Outcome {
    (true, text.to_string(), None, false)
}

fn run_outcome(branch: TestRun, base: Option<TestRun>) -> Outcome {
    use VerifyErrorCode::{TestInfraError, Timeout};
    match (branch, base) {
        (TestRun::Timeout, _) => failure(Timeout, "the test run on the branch timed out".into()),
        (TestRun::Infra(why), _) => failure(
            TestInfraError,
            format!("the test could not run on the branch: {why}"),
        ),
        (TestRun::Broken(pattern), _) => not_proven(&format!(
            "the test does not build or load on the branch (`{pattern}`), so it is not evidence"
        )),
        (TestRun::Passed, _) => not_proven(
            "the test written for this finding passes on the branch, so it was not reproduced",
        ),
        (TestRun::Failed, Some(TestRun::Passed)) => (
            true,
            "a test written for this finding fails on the branch and passes on the base".into(),
            None,
            true,
        ),
        (TestRun::Failed, Some(TestRun::Failed | TestRun::Broken(_))) => not_proven(
            "the test fails on the base too, so it does not tell the branch from the base",
        ),
        (TestRun::Failed, Some(TestRun::Timeout)) => {
            failure(Timeout, "the test run on the base timed out".into())
        }
        (TestRun::Failed, Some(TestRun::Infra(why))) => failure(
            TestInfraError,
            format!("the test could not run on the base: {why}"),
        ),
        (TestRun::Failed, None) => failure(
            TestInfraError,
            "the test failed on the branch but was not run on the base".into(),
        ),
    }
}
