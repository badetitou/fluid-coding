//! Opening a pull/merge request from a task: what the decision bar may offer, what the server
//! answers, and the title and body a task contributes. Pure: the server pushes and talks to the forge.

use serde::{Deserialize, Serialize};

use super::model::{Task, TaskSource};
use crate::ForgeKind;

/// Wire shape of `GET /api/tasks/{key}/pull-request`. `provider` is the forge with a connected
/// account for this project, or `null`: the bar then offers a local merge instead.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct PullRequestOffer {
    #[serde(default)]
    pub provider: Option<ForgeKind>,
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

    #[test]
    fn shared_fixture_matches_the_wire_shape() {
        let value: serde_json::Value = serde_json::from_str(FIXTURE).expect("fixture");
        let offer: PullRequestOffer =
            serde_json::from_value(value["offer"].clone()).expect("offer");
        assert_eq!(offer.provider, Some(ForgeKind::GitHub));
        let none: PullRequestOffer = serde_json::from_value(value["none"].clone()).expect("none");
        assert_eq!(none, PullRequestOffer::default());
        let opened: OpenedPullRequest =
            serde_json::from_value(value["opened"].clone()).expect("opened");
        assert_eq!(opened.number, 21);
        assert_eq!(
            serde_json::to_value(&opened).expect("serialize"),
            value["opened"]
        );
    }
}
