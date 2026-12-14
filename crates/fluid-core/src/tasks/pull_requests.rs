//! Pull requests linked to a forge task, and what their CI checks add up to. Pure: the server reads
//! the forge; this module decides which requests belong to a task and aggregates their checks.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::model::Task;
use super::providers::branch_name;
use crate::{ForgeCheck, ForgeCheckStatus, ForgeReviewState, ForgeReviewSummary};

/// Words that, placed before `#N` in a request body, make the request close issue `N`.
const CLOSING_KEYWORDS: &[&str] = &[
    "close", "closes", "closed", "fix", "fixes", "fixed", "resolve", "resolves", "resolved",
];

/// A request read from the forge repository, with what linking needs: its body and head commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkCandidate {
    pub number: u64,
    pub review: ForgeReviewSummary,
    pub body: String,
    pub head_sha: String,
}

/// The aggregated outcome of a request's checks. `None` means the request has no checks at all,
/// which is a state of its own and not a pass.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ChecksState {
    Success,
    Failure,
    Pending,
    None,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PullRequestChecks {
    pub state: ChecksState,
    #[serde(default)]
    pub items: Vec<ForgeCheck>,
}

/// One request linked to a task, as the task panel shows it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LinkedPullRequest {
    pub number: u64,
    pub title: String,
    pub state: ForgeReviewState,
    #[serde(default)]
    pub draft: bool,
    /// The request cannot merge into its base as it is: the forge reports a merge conflict.
    #[serde(default)]
    pub conflicting: bool,
    pub url: String,
    pub checks: PullRequestChecks,
}

/// Wire shape of `GET /api/tasks/{key}/pull-requests`. An empty list means no linked request.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct TaskPullRequests {
    #[serde(default)]
    pub pull_requests: Vec<LinkedPullRequest>,
}

/// Wire shape of `GET /api/tasks/checks`. One aggregated state per requested task key, so the
/// board reads every visible card in one request. A key is absent when no request is linked.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct TaskChecks {
    #[serde(default)]
    pub checks: BTreeMap<String, ChecksState>,
}

/// Folds the states of every request linked to one task. A failure wins, then a pending request;
/// a request without checks does not hide a state carried by another request.
pub fn merge_check_states(states: impl IntoIterator<Item = ChecksState>) -> ChecksState {
    use ChecksState::{Failure, None, Pending, Success};
    states
        .into_iter()
        .fold(None, |left, right| match (left, right) {
            (Failure, _) | (_, Failure) => Failure,
            (Pending, _) | (_, Pending) => Pending,
            (Success, _) | (_, Success) => Success,
            (None, None) => None,
        })
}

/// A request belongs to a task when it comes from the task's branch, or its body closes the task's
/// issue with a closing keyword (`Closes #12`, `Fixes #12`, ...). A bare `Refs #12` does not link.
pub fn linked_candidates<'a>(
    task: &Task,
    candidates: &'a [LinkCandidate],
) -> Vec<&'a LinkCandidate> {
    let branch = task.branch.clone().unwrap_or_else(|| branch_name(task));
    candidates
        .iter()
        .filter(|candidate| {
            candidate.review.source_branch == branch
                || task
                    .number
                    .is_some_and(|number| closes_issue(&candidate.body, number))
        })
        .collect()
}

fn closes_issue(body: &str, number: u64) -> bool {
    let target = format!("#{number}");
    body.split_whitespace()
        .collect::<Vec<_>>()
        .windows(2)
        .any(|pair| {
            let keyword = pair[0].trim_end_matches(':').to_ascii_lowercase();
            let reference = pair[1].trim_end_matches(|c: char| !c.is_ascii_digit());
            CLOSING_KEYWORDS.contains(&keyword.as_str()) && reference == target
        })
}

/// Aggregates check outcomes. A failure wins, then a pending check; a request is a success only
/// when at least one check passed. Checks whose outcome is unknown count as pending when nothing
/// else decides, so an unreadable result never shows as green.
pub fn aggregate_checks(checks: &[ForgeCheck]) -> ChecksState {
    let has = |wanted: ForgeCheckStatus| checks.iter().any(|check| check.status == wanted);
    if checks.is_empty() {
        ChecksState::None
    } else if has(ForgeCheckStatus::Failed) {
        ChecksState::Failure
    } else if has(ForgeCheckStatus::Pending) || !has(ForgeCheckStatus::Passed) {
        ChecksState::Pending
    } else {
        ChecksState::Success
    }
}

impl LinkedPullRequest {
    pub fn from_candidate(candidate: &LinkCandidate, checks: Vec<ForgeCheck>) -> Self {
        Self {
            number: candidate.number,
            title: candidate.review.title.clone(),
            state: candidate.review.state,
            draft: candidate.review.draft,
            conflicting: false,
            url: candidate.review.url.clone(),
            checks: PullRequestChecks {
                state: aggregate_checks(&checks),
                items: checks,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ForgeKind, TaskSource, TaskStatus};

    const FIXTURE: &str = include_str!("../../../../fixtures/contracts/task-pull-requests.json");
    const CHECKS_FIXTURE: &str = include_str!("../../../../fixtures/contracts/task-checks.json");

    fn check(status: ForgeCheckStatus) -> ForgeCheck {
        ForgeCheck {
            name: "ci".to_string(),
            status,
            url: None,
        }
    }

    fn task(number: u32, branch: Option<&str>) -> Task {
        Task {
            version: 1,
            key: format!("github:owner/repo#{number}"),
            source: TaskSource::Github,
            number: Some(u64::from(number)),
            title: "Show linked PRs".to_string(),
            body: String::new(),
            status: TaskStatus::InProgress,
            parent: None,
            children: Vec::new(),
            labels: Vec::new(),
            assignees: Vec::new(),
            milestone: None,
            branch: branch.map(str::to_string),
            remote_url: None,
            remote_key: None,
            created_at: "2026-11-01T00:00:00Z".to_string(),
            updated_at: "2026-11-01T00:00:00Z".to_string(),
            links: Default::default(),
            nesting: Default::default(),
            autowork: false,
            orchestration: Default::default(),
        }
    }

    fn candidate(number: u64, source_branch: &str, body: &str) -> LinkCandidate {
        LinkCandidate {
            number,
            body: body.to_string(),
            head_sha: "abc123".to_string(),
            review: ForgeReviewSummary {
                id: format!("github:owner/repo#{number}"),
                account_id: "acct".to_string(),
                kind: ForgeKind::GitHub,
                title: format!("PR {number}"),
                author: "alice".to_string(),
                state: ForgeReviewState::Open,
                source_branch: source_branch.to_string(),
                target_branch: "main".to_string(),
                draft: false,
                url: format!("https://github.com/owner/repo/pull/{number}"),
                updated_at: "2026-11-02T00:00:00Z".to_string(),
            },
        }
    }

    #[test]
    fn aggregates_failure_over_pending_over_success() {
        use ForgeCheckStatus::{Failed, Passed, Pending, Unknown};
        assert_eq!(aggregate_checks(&[]), ChecksState::None);
        assert_eq!(
            aggregate_checks(&[check(Passed), check(Passed)]),
            ChecksState::Success
        );
        assert_eq!(
            aggregate_checks(&[check(Passed), check(Pending)]),
            ChecksState::Pending
        );
        assert_eq!(
            aggregate_checks(&[check(Pending), check(Failed)]),
            ChecksState::Failure
        );
        assert_eq!(aggregate_checks(&[check(Unknown)]), ChecksState::Pending);
        assert_eq!(
            aggregate_checks(&[check(Passed), check(Unknown)]),
            ChecksState::Success
        );
    }

    #[test]
    fn links_by_task_branch_and_closing_keyword_only() {
        let task = task(95, Some("95-show-linked-prs"));
        let candidates = vec![
            candidate(1, "95-show-linked-prs", ""),
            candidate(2, "feature/other", "Closes #95."),
            candidate(3, "feature/other", "Refs #95"),
            candidate(4, "feature/other", "Closes #951"),
            candidate(5, "feature/other", "fixes:  #95"),
        ];
        let linked: Vec<u64> = linked_candidates(&task, &candidates)
            .iter()
            .map(|candidate| candidate.number)
            .collect();
        assert_eq!(linked, vec![1, 2, 5]);
    }

    #[test]
    fn falls_back_to_the_branch_a_task_would_get() {
        let task = task(95, None);
        let candidates = vec![
            candidate(1, &branch_name(&task), ""),
            candidate(2, "main", ""),
        ];
        let linked = linked_candidates(&task, &candidates);
        assert_eq!(linked.len(), 1);
        assert_eq!(linked[0].number, 1);
    }

    #[test]
    fn shared_fixture_matches_the_wire_shape() {
        let parsed: TaskPullRequests = serde_json::from_str(FIXTURE).expect("fixture");
        assert_eq!(parsed.pull_requests.len(), 3);
        let states: Vec<ChecksState> = parsed
            .pull_requests
            .iter()
            .map(|pr| pr.checks.state)
            .collect();
        assert_eq!(
            states,
            vec![
                ChecksState::Failure,
                ChecksState::Pending,
                ChecksState::None
            ]
        );
        let back = serde_json::to_string(&parsed).expect("serialize");
        let again: TaskPullRequests = serde_json::from_str(&back).expect("round trip");
        assert_eq!(again, parsed);
    }

    #[test]
    fn the_shared_checks_fixture_round_trips_and_leaves_no_pr_absent() {
        let parsed: TaskChecks = serde_json::from_str(CHECKS_FIXTURE).expect("checks fixture");
        assert_eq!(
            parsed.checks.get("github:o/r#1"),
            Some(&ChecksState::Success)
        );
        assert_eq!(
            parsed.checks.get("github:o/r#2"),
            Some(&ChecksState::Failure)
        );
        assert_eq!(
            parsed.checks.get("github:o/r#3"),
            Some(&ChecksState::Pending)
        );
        assert_eq!(parsed.checks.get("github:o/r#4"), Some(&ChecksState::None));
        assert!(!parsed.checks.contains_key("github:o/r#5"));
        let back = serde_json::to_string(&parsed).expect("serialize");
        let again: TaskChecks = serde_json::from_str(&back).expect("round trip");
        assert_eq!(again, parsed);
    }

    #[test]
    fn merges_the_states_of_several_linked_requests() {
        use ChecksState::{Failure, None, Pending, Success};
        assert_eq!(merge_check_states([]), None);
        assert_eq!(merge_check_states([None]), None);
        assert_eq!(merge_check_states([None, Success]), Success);
        assert_eq!(merge_check_states([Success, Pending]), Pending);
        assert_eq!(merge_check_states([Pending, Failure, Success]), Failure);
    }

    #[test]
    fn from_candidate_aggregates_the_checks_it_is_given() {
        let linked = LinkedPullRequest::from_candidate(
            &candidate(7, "95-show-linked-prs", ""),
            vec![check(ForgeCheckStatus::Passed)],
        );
        assert_eq!(linked.number, 7);
        assert_eq!(linked.checks.state, ChecksState::Success);
        assert_eq!(linked.checks.items.len(), 1);
    }
}
