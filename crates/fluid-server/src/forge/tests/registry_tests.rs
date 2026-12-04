//! One test per operation family through the registry lookup (`bind_in`), not the `builtin(kind)`
//! shim, so plugin selection is covered: the kind picks `forge:<slug>` from the registry, and a
//! registry without that plugin refuses.

use fluid_core::{ForgeKind, NewIssue, NewReview, PluginRegistry, Task};
use serde_json::json;

use super::{MockServer, add, input, temp_home};
use crate::forge::{
    ForgeService,
    select::{Chosen, bind_in},
};

fn registry(service: &ForgeService) -> PluginRegistry {
    crate::plugin_registry::builtin_registry(Some(service.plugins()), None).0
}

async fn connected(kind: ForgeKind, suffix: &str, mock: &MockServer) -> ForgeService {
    let service = ForgeService::new(temp_home());
    add(
        &service,
        input(
            kind,
            Some(format!("{}/{suffix}", mock.base_url())),
            "tok_registry_secret_1234",
        ),
    )
    .await;
    service
}

#[tokio::test]
async fn issues_go_through_the_plugin_the_registry_names() {
    let mock = MockServer::github();
    let service = connected(ForgeKind::GitHub, "api/v3", &mock).await;
    let registry = registry(&service);
    let forge =
        bind_in(&service, &registry, ForgeKind::GitHub, &Chosen::new()).expect("github plugin");
    let issue = NewIssue {
        title: "Via registry".into(),
        body: "Body".into(),
        labels: vec!["agents".into()],
    };
    let created = forge
        .create_issue("badetitou/fluid", &issue)
        .await
        .expect("created");
    assert_eq!(created["number"], 77);
    forge
        .close_issue("badetitou/fluid", 12)
        .await
        .expect("closed");
    let writes = mock.writes();
    assert_eq!(writes[0].0, "/api/v3/repos/badetitou/fluid/issues");
    assert_eq!(writes[1].1, json!({ "state": "closed" }));
}

#[tokio::test]
async fn opening_a_review_goes_through_the_plugin_the_registry_names() {
    let mock = MockServer::gitlab();
    let service = connected(ForgeKind::GitLab, "api/v4", &mock).await;
    let registry = registry(&service);
    let forge =
        bind_in(&service, &registry, ForgeKind::GitLab, &Chosen::new()).expect("gitlab plugin");
    let review = NewReview {
        title: "Via registry".into(),
        body: "Body".into(),
        head: "work".into(),
        base: "main".into(),
    };
    let created = forge
        .create_review("group/proj", &review)
        .await
        .expect("created");
    assert_eq!(created.number, 4);
    assert_eq!(
        mock.writes()[0].0,
        "/api/v4/projects/group%2Fproj/merge_requests"
    );
}

#[tokio::test]
async fn linked_requests_go_through_the_plugin_the_registry_names() {
    let mock = MockServer::github();
    let service = connected(ForgeKind::GitHub, "api/v3", &mock).await;
    let registry = registry(&service);
    let forge =
        bind_in(&service, &registry, ForgeKind::GitHub, &Chosen::new()).expect("github plugin");
    let task: Task = serde_json::from_value(json!({
        "version": 1, "key": "github:badetitou/fluid#3", "source": "github", "number": 3,
        "title": "Show linked PRs", "status": "in_progress", "branch": "forge-port",
        "createdAt": "2026-11-01T00:00:00Z", "updatedAt": "2026-11-01T00:00:00Z",
    }))
    .expect("task");
    let linked = forge
        .linked_pull_requests("badetitou/fluid", &task)
        .await
        .expect("linked");
    assert_eq!(linked.len(), 1);
    assert_eq!(linked[0].number, 8);
}

#[tokio::test]
async fn a_registry_without_the_plugin_refuses_the_kind() {
    let service = ForgeService::new(temp_home());
    let (empty, _) = crate::plugin_registry::builtin_registry(Some(Vec::new()), None);
    let Err(error) = bind_in(&service, &empty, ForgeKind::GitLab, &Chosen::new()) else {
        panic!("an unregistered forge must not bind");
    };
    assert!(error.message().contains("forge:gitlab is not available"));
}
