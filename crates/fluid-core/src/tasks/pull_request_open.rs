//! Opening a pull/merge request from a task: what the decision bar may offer, what the server
//! answers, and the title and body a task contributes. Pure: the server pushes and talks to the forge.

use serde::{Deserialize, Serialize};

use super::model::{Task, TaskSource};
use super::pull_requests::LinkedPullRequest;
use crate::{ForgeKind, ForgeReviewState};

/// Where a request that already exists stands. `Draft` is an open request not yet ready for review.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ExistingPullRequestState {
    Open,
    Draft,
    Merged,
    Closed,
}

/// The request that already exists for a task's branch: enough for the bar to link it and say where
/// it stands, instead of offering to open another.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ExistingPullRequest {
    pub number: u64,
    pub url: String,
    pub state: ExistingPullRequestState,
}

impl ExistingPullRequest {
    /// The request that stands for a task among those linked to it: a live one (open or draft)
    /// first, then a merged one, then a closed one; the newest number wins inside each rank.
    pub fn pick(linked: &[LinkedPullRequest]) -> Option<Self> {
        let rank = |pr: &LinkedPullRequest| match pr.state {
            ForgeReviewState::Open => 2,
            ForgeReviewState::Merged => 1,
            ForgeReviewState::Closed => 0,
        };
        let best = linked.iter().max_by_key(|pr| (rank(pr), pr.number))?;
        Some(Self {
            number: best.number,
            url: best.url.clone(),
            state: match best.state {
                ForgeReviewState::Open if best.draft => ExistingPullRequestState::Draft,
                ForgeReviewState::Open => ExistingPullRequestState::Open,
                ForgeReviewState::Merged => ExistingPullRequestState::Merged,
                ForgeReviewState::Closed => ExistingPullRequestState::Closed,
            },
        })
    }
}

/// Wire shape of `GET /api/tasks/{key}/pull-request`. `provider` is the forge with a connected
/// account for this project, or `null`: the bar then offers a local merge instead. `existing` is
/// the request already on the forge for the task's branch; absent when there is none, or when the
/// forge cannot be asked (GitLab), in which case the bar keeps offering to open one.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct PullRequestOffer {
    #[serde(default)]
    pub provider: Option<ForgeKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub existing: Option<ExistingPullRequest>,
}

/// Wire shape of `POST /api/tasks/{key}/pull-request`: the request the forge created.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OpenedPullRequest {
    pub provider: ForgeKind,
    pub number: u64,
    pub url: String,
}

/// Title and body of the request for `task`. A forge task closes its own issue; a local task's number
/// means nothing on the forge, so it is never written as `#N`.
pub fn pull_request_text(task: &Task) -> (String, String) {
    let mut body = task.body.trim().to_string();
    if task.source != TaskSource::Local
        && let Some(number) = task.number
    {
        if !body.is_empty() {
            body.push_str("\n\n");
        }
        body.push_str(&format!("Closes #{number}"));
    }
    (task.title.trim().to_string(), body)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str =
        include_str!("../../../../fixtures/contracts/task-pull-request-open.json");

    fn task(source: TaskSource, number: u64, body: &str) -> Task {
        let mut task = Task::local(number, "Show linked PRs", "2026-11-01T00:00:00Z");
        task.source = source;
        task.body = body.into();
        task
    }

    #[test]
    fn a_local_task_never_closes_a_forge_issue() {
        let (title, body) = pull_request_text(&task(TaskSource::Local, 7, "Does the thing."));
        assert_eq!(title, "Show linked PRs");
        assert_eq!(body, "Does the thing.");
    }

    #[test]
    fn a_forge_task_closes_its_issue() {
        let (_, body) = pull_request_text(&task(TaskSource::Github, 95, "Does the thing."));
        assert_eq!(body, "Does the thing.\n\nCloses #95");
        let (_, body) = pull_request_text(&task(TaskSource::Gitlab, 3, ""));
        assert_eq!(body, "Closes #3");
    }

    fn linked(number: u64, state: ForgeReviewState, draft: bool) -> LinkedPullRequest {
        LinkedPullRequest {
            number,
            title: format!("PR {number}"),
            state,
            draft,
            conflicting: false,
            url: format!("https://github.com/o/r/pull/{number}"),
            checks: crate::PullRequestChecks {
                state: crate::ChecksState::None,
                items: Vec::new(),
            },
        }
    }

    #[test]
    fn no_linked_request_means_no_existing_one() {
        assert_eq!(ExistingPullRequest::pick(&[]), None);
    }

    #[test]
    fn a_live_request_wins_over_a_merged_or_closed_one() {
        let picked = ExistingPullRequest::pick(&[
            linked(9, ForgeReviewState::Merged, false),
            linked(4, ForgeReviewState::Open, true),
            linked(10, ForgeReviewState::Closed, false),
        ])
        .expect("a request");
        assert_eq!(picked.number, 4);
        assert_eq!(picked.state, ExistingPullRequestState::Draft);
    }

    #[test]
    fn merged_beats_closed_and_the_newest_breaks_ties() {
        let picked = ExistingPullRequest::pick(&[
            linked(3, ForgeReviewState::Closed, false),
            linked(2, ForgeReviewState::Merged, false),
            linked(1, ForgeReviewState::Merged, false),
        ])
        .expect("a request");
        assert_eq!(
            (picked.number, picked.state),
            (2, ExistingPullRequestState::Merged)
        );
        let picked = ExistingPullRequest::pick(&[
            linked(3, ForgeReviewState::Closed, false),
            linked(5, ForgeReviewState::Closed, false),
        ])
        .expect("a request");
        assert_eq!(
            (picked.number, picked.state),
            (5, ExistingPullRequestState::Closed)
        );
    }

    #[test]
    fn shared_fixture_matches_the_wire_shape() {
        let value: serde_json::Value = serde_json::from_str(FIXTURE).expect("fixture");
        let offer: PullRequestOffer =
            serde_json::from_value(value["offer"].clone()).expect("offer");
        assert_eq!(offer.provider, Some(ForgeKind::GitHub));
        let none: PullRequestOffer = serde_json::from_value(value["none"].clone()).expect("none");
        assert_eq!(none, PullRequestOffer::default());
        let existing: PullRequestOffer =
            serde_json::from_value(value["existing"].clone()).expect("existing");
        assert_eq!(
            existing.existing.as_ref().map(|pr| pr.state),
            Some(ExistingPullRequestState::Draft)
        );
        assert_eq!(
            serde_json::to_value(&existing).expect("serialize"),
            value["existing"]
        );
        let opened: OpenedPullRequest =
            serde_json::from_value(value["opened"].clone()).expect("opened");
        assert_eq!(opened.number, 21);
        assert_eq!(
            serde_json::to_value(&opened).expect("serialize"),
            value["opened"]
        );
    }
}
