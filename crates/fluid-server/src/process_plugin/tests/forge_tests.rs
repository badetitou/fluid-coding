//! `ProcessForge` over the scripted reference plugin: operations, capabilities, the wire it sends.

use fluid_core::{
    DeviceStep, ForgeCredentials, ForgeError, ForgeKind, ForgeOperation, ForgePort,
    ForgeReviewState, NewReview,
};
use serde_json::{Value, json};

use super::{contract, manifest, spec_of, temp_path};
use crate::process_plugin::ProcessForge;

pub(super) const TOKEN: &str = "fixture-token-value";

pub(super) const ALL: &[&str] = &[
    "forge/listReviews",
    "forge/getReview",
    "forge/openReviews",
    "forge/createReview",
    "forge/mergeReview",
    "forge/listIssues",
    "forge/closeIssue",
    "forge/linkSubIssue",
    "forge/deviceSignIn",
];

pub(super) fn credentials() -> ForgeCredentials {
    ForgeCredentials {
        account_id: "acct-gh-1".into(),
        kind: ForgeKind::GitHub,
        base_url: Some("https://ghe.example.com".into()),
        token: TOKEN.into(),
    }
}

pub(super) fn forge(args: &[&str], capabilities: &[&str]) -> ProcessForge {
    let manifest = manifest(
        "refforge",
        "forge",
        "ref_forge.py",
        args,
        json!({ "provider": "github", "host": "git.acme.test" }),
        capabilities,
    );
    let spec = spec_of(&manifest);
    ProcessForge::from_manifest(manifest, spec).expect("forge")
}

#[tokio::test]
async fn list_reviews_goes_through_the_plugin() {
    let forge = forge(&[], ALL);
    let all = forge
        .list_reviews(&credentials(), None)
        .await
        .expect("list");
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].title, "Reference review 7");
    let open = forge
        .list_reviews(&credentials(), Some(ForgeReviewState::Open))
        .await
        .expect("open");
    assert_eq!(open.len(), 1);
    let detail = forge.get_review(&credentials(), "github:acme/app#7").await;
    assert_eq!(detail.expect("detail").summary.id, "github:acme/app#7");
}

#[tokio::test]
async fn the_other_operations_round_trip() {
    let forge = forge(&[], ALL);
    let credentials = credentials();
    assert_eq!(
        forge
            .open_reviews(&credentials, "acme/app")
            .await
            .expect("open")
            .len(),
        1
    );
    let review = NewReview {
        title: "T".into(),
        body: "B".into(),
        head: "feature".into(),
        base: "main".into(),
    };
    let created = forge.create_review(&credentials, "acme/app", &review).await;
    assert_eq!(created.expect("created").number, 9);
    forge
        .merge_review(&credentials, "acme/app", 9)
        .await
        .expect("merged");
    assert_eq!(
        forge
            .list_issues(&credentials, "acme/app")
            .await
            .expect("issues")
            .len(),
        1
    );
    forge
        .close_issue(&credentials, "acme/app", 1)
        .await
        .expect("closed");
    let grant = forge.device_start().await.expect("grant");
    assert_eq!(grant.user_code, "ABCD-1234");
    assert_eq!(
        forge.device_poll(&grant.device_code).await,
        Ok(DeviceStep::Pending)
    );
}

#[tokio::test]
async fn an_operation_the_manifest_does_not_list_is_refused_before_any_process_starts() {
    let marker = temp_path("pid");
    let marker_arg = marker.to_string_lossy().into_owned();
    let forge = forge(&["pid", &marker_arg], &["forge/listReviews"]);
    assert!(forge.supports(ForgeOperation::ListReviews));
    assert!(!forge.supports(ForgeOperation::CloseIssue));
    let refused = forge.close_issue(&credentials(), "acme/app", 1).await;
    assert_eq!(
        refused,
        Err(ForgeError::unsupported(
            "refforge",
            ForgeOperation::CloseIssue
        ))
    );
    assert!(!marker.exists(), "no process was started");
}

#[tokio::test]
async fn a_method_the_plugin_does_not_know_reads_as_unsupported() {
    // The manifest lists the capability, the plugin answers "method not found".
    let forge = forge(&[], ALL);
    let refused = forge.link_sub_issue(&credentials(), "acme/app", 1, 2).await;
    assert_eq!(
        refused,
        Err(ForgeError::unsupported(
            "refforge",
            ForgeOperation::LinkSubIssue
        ))
    );
}

#[test]
fn the_provider_and_the_claimed_remotes_come_from_the_manifest() {
    let forge = forge(&[], ALL);
    assert_eq!(forge.kind(), ForgeKind::GitHub);
    assert_eq!(
        forge
            .repository_slug("git@git.acme.test:team/app.git")
            .as_deref(),
        Some("team/app")
    );
    assert_eq!(forge.repository_slug("git@github.com:team/app.git"), None);
}

#[tokio::test]
async fn the_params_are_the_fixture_params() {
    // What the plugin receives from the kernel is what docs/contracts shows.
    let fixture = contract();
    let dump = temp_path("dump.json");
    let dump_arg = dump.to_string_lossy().into_owned();
    let forge = forge(&["dump", &dump_arg], ALL);
    forge
        .list_reviews(&credentials(), Some(ForgeReviewState::Open))
        .await
        .expect("list");
    let seen: Value =
        serde_json::from_str(&std::fs::read_to_string(&dump).expect("dump")).expect("json");
    assert_eq!(
        seen["params"],
        fixture["forge"]["listReviews"]["request"]["params"]
    );
    let review = NewReview {
        title: "T".into(),
        body: "B".into(),
        head: "feature".into(),
        base: "main".into(),
    };
    let mut plain = credentials();
    plain.base_url = None;
    forge
        .create_review(&plain, "acme/app", &review)
        .await
        .expect("created");
    let seen: Value =
        serde_json::from_str(&std::fs::read_to_string(&dump).expect("dump")).expect("json");
    assert_eq!(
        seen["params"],
        fixture["forge"]["createReview"]["request"]["params"]
    );
    let _ = std::fs::remove_file(dump);
}
