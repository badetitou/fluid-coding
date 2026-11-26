use super::*;
use serde_json::json;

#[test]
fn request_wire_shape_is_tagged_camel_case() {
    assert_eq!(
        serde_json::to_value(ForgeRequest::ListAccounts).expect("serialize"),
        json!({"kind": "listAccounts"})
    );
    let listed = ForgeRequest::ListReviews {
        account_id: "acct-gh".into(),
        state: Some(ForgeReviewState::Open),
    };
    assert_eq!(
        serde_json::to_value(&listed).expect("serialize"),
        json!({"kind": "listReviews", "accountId": "acct-gh", "state": "open"})
    );
    let without_state = serde_json::from_value::<ForgeRequest>(json!({
        "kind": "listReviews",
        "accountId": "acct-gh"
    }))
    .expect("parse");
    assert_eq!(
        without_state,
        ForgeRequest::ListReviews {
            account_id: "acct-gh".into(),
            state: None,
        }
    );

    let added = ForgeRequest::AddAccount(sample_input());
    let wire = serde_json::to_value(&added).expect("serialize");
    assert_eq!(
        wire,
        json!({
            "kind": "addAccount",
            "input": {
                "kind": "github",
                "label": "GitHub",
                "baseUrl": null,
                "username": "octocat",
                "token": "ghp_12345678",
                "scopes": ["repo"]
            }
        })
    );
    assert_eq!(
        serde_json::from_value::<ForgeRequest>(wire).expect("parse"),
        added
    );

    let got = ForgeRequest::GetReview {
        account_id: "acct-gh".into(),
        id: review_id(ForgeKind::GitHub, "badetitou/fluid", 8),
    };
    let wire = serde_json::to_value(&got).expect("serialize");
    assert_eq!(
        serde_json::from_value::<ForgeRequest>(wire).expect("parse"),
        got
    );
}

#[test]
fn response_wire_shape_is_tagged_camel_case() {
    let removed = ForgeResponse::Removed {
        id: "acct-gh".into(),
    };
    assert_eq!(
        serde_json::to_value(&removed).expect("serialize"),
        json!({"kind": "removed", "id": "acct-gh"})
    );
    let reviews = ForgeResponse::Reviews(vec![sample_detail().summary]);
    let wire = serde_json::to_value(&reviews).expect("serialize");
    assert!(wire["kind"] == "reviews" && wire["reviews"].is_array());
    assert_eq!(
        serde_json::from_value::<ForgeResponse>(wire).expect("parse"),
        reviews
    );
    let detail = ForgeResponse::Review(sample_detail());
    let wire = serde_json::to_value(&detail).expect("serialize");
    assert_eq!(
        serde_json::from_value::<ForgeResponse>(wire).expect("parse"),
        detail
    );
}
