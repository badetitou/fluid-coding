use fluid_core::{ChecksState, ForgeKind, ForgeReviewState, LinkedPullRequest, Task};
use serde_json::json;

use super::{MockServer, add, input, temp_home};
use crate::forge::ForgeService;

/// A GitHub task on the mock repository `badetitou/fluid`; only the fields linking reads matter.
fn task(number: u64, branch: &str) -> Task {
    serde_json::from_value(json!({
        "version": 1,
        "key": format!("github:badetitou/fluid#{number}"),
        "source": "github",
        "number": number,
        "title": "Show linked PRs",
        "status": "in_progress",
        "branch": branch,
        "createdAt": "2026-11-01T00:00:00Z",
        "updatedAt": "2026-11-01T00:00:00Z",
    }))
    .expect("task")
}

async fn github_service(mock: &MockServer) -> (ForgeService, String) {
    let service = ForgeService::new(temp_home());
    let id = add(
        &service,
        input(
            ForgeKind::GitHub,
            Some(format!("{}/api/v3", mock.base_url())),
            "ghp_linked_secret_1234",
        ),
    )
    .await;
    (service, id)
}

#[tokio::test]
async fn a_task_shows_its_pull_request_with_aggregated_checks() {
    let mock = MockServer::start(ForgeKind::GitHub);
    let (service, _) = github_service(&mock).await;

    let linked = service
        .linked_pull_requests("badetitou/fluid", &task(3, "forge-port"))
        .await
        .expect("linked pull requests");

    assert_eq!(linked.len(), 1);
    let pr = &linked[0];
    assert_eq!(pr.number, 8);
    assert_eq!(pr.state, ForgeReviewState::Open);
    assert_eq!(pr.url, "https://github.com/badetitou/fluid/pull/8");
    // One check passed and one is still running: the request is pending, not green.
    assert_eq!(pr.checks.state, ChecksState::Pending);
    // The forge reports the request as not mergeable: a merge conflict.
    assert!(pr.conflicting);
    let names: Vec<&str> = pr
        .checks
        .items
        .iter()
        .map(|check| check.name.as_str())
        .collect();
    assert_eq!(names, vec!["build", "lint"]);
}

#[tokio::test]
async fn a_request_without_checks_reports_no_checks_not_a_pass() {
    let mock = MockServer::start(ForgeKind::GitHub);
    let (service, _) = github_service(&mock).await;

    let linked = service
        .linked_pull_requests("badetitou/fluid", &task(4, "parser-fix"))
        .await
        .expect("linked pull requests");

    assert_eq!(linked.len(), 1);
    assert_eq!(linked[0].number, 9);
    assert_eq!(linked[0].state, ForgeReviewState::Merged);
    assert!(!linked[0].conflicting);
    assert_eq!(
        linked[0].checks,
        fluid_core::PullRequestChecks {
            state: ChecksState::None,
            items: Vec::new(),
        }
    );
}

#[tokio::test]
async fn a_task_without_a_matching_request_gets_an_empty_list() {
    let mock = MockServer::start(ForgeKind::GitHub);
    let (service, _) = github_service(&mock).await;

    let linked: Vec<LinkedPullRequest> = service
        .linked_pull_requests("badetitou/fluid", &task(5, "unrelated-branch"))
        .await
        .expect("linked pull requests");

    assert!(linked.is_empty());
}

#[tokio::test]
async fn a_batch_lists_the_repository_once_and_omits_tasks_without_a_request() {
    let mut mock = MockServer::start(ForgeKind::GitHub);
    let (service, _) = github_service(&mock).await;

    let states = service
        .linked_check_states(
            "badetitou/fluid",
            &[
                task(3, "forge-port"),
                task(4, "parser-fix"),
                task(5, "unrelated"),
            ],
        )
        .await
        .expect("batch of CI states");

    assert_eq!(states.len(), 2);
    assert_eq!(states["github:badetitou/fluid#3"], ChecksState::Pending);
    assert_eq!(states["github:badetitou/fluid#4"], ChecksState::None);
    assert!(!states.contains_key("github:badetitou/fluid#5"));
    let pulls = mock
        .paths()
        .iter()
        .filter(|path| path.contains("/pulls?state=all"))
        .count();
    assert_eq!(pulls, 1, "one repository listing for the whole batch");
    mock.stop();
}

#[tokio::test]
async fn an_unreachable_forge_is_an_error_not_an_empty_panel() {
    // Port 1 refuses connections: the read must fail visibly instead of looking like "no PRs".
    let service = ForgeService::new(temp_home());
    add(
        &service,
        input(
            ForgeKind::GitHub,
            Some("http://127.0.0.1:1/api/v3".to_string()),
            "ghp_unreachable_secret_5678",
        ),
    )
    .await;

    let result = service
        .linked_pull_requests("badetitou/fluid", &task(3, "forge-port"))
        .await;

    let error = result.expect_err("unreachable forge must fail");
    assert!(!error.to_string().contains("ghp_unreachable_secret"));
}
