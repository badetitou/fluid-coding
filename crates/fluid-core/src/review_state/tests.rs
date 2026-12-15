use super::*;

const FIXTURE: &str = include_str!("../../../../fixtures/contracts/review-state.json");

fn key() -> ReviewKey {
    ReviewKey {
        project: "p".into(),
        repo: ".".into(),
        base: "main".into(),
        branch: "feature/x".into(),
    }
}

fn mark(kind: MarkKind, hash: Option<&str>) -> StoredMark {
    StoredMark {
        kind,
        hash: hash.map(str::to_string),
        at: "2026-12-07T09:00:00Z".into(),
        head_at_mark: Some("abc".into()),
    }
}

fn current(entries: &[(&str, Option<&str>)]) -> CurrentHashes {
    entries
        .iter()
        .map(|(path, hash)| (path.to_string(), hash.map(str::to_string)))
        .collect()
}

#[test]
fn status_follows_the_hash() {
    let viewed = mark(MarkKind::Viewed, Some("h1"));
    assert_eq!(mark_status(None, Some("h1")), ReviewStatus::Unviewed);
    assert_eq!(mark_status(Some(&viewed), Some("h1")), ReviewStatus::Viewed);
    assert_eq!(
        mark_status(Some(&viewed), Some("h2")),
        ReviewStatus::Changed
    );
    assert_eq!(mark_status(Some(&viewed), None), ReviewStatus::Changed);
    let skimmed = mark(MarkKind::Skimmed, None);
    assert_eq!(mark_status(Some(&skimmed), None), ReviewStatus::Skimmed);
    assert_eq!(
        mark_status(Some(&skimmed), Some("h")),
        ReviewStatus::Changed
    );
}

#[test]
fn a_changed_hash_keeps_the_mark_and_its_kind() {
    let mut state = StoredState::empty(key());
    state
        .marks
        .insert("a".into(), mark(MarkKind::Viewed, Some("old")));
    let response = build_review_response(&state, false, &current(&[("a", Some("new"))]), None);
    assert_eq!(response.files[0].status, ReviewStatus::Changed);
    assert_eq!(response.files[0].kind, Some(MarkKind::Viewed));
    assert_eq!(response.files[0].hash.as_deref(), Some("new"));
    assert_eq!(response.totals.changed, 1);
    assert!(state.marks.contains_key("a"));
}

#[test]
fn marks_leaving_the_change_set_are_orphans_and_kept() {
    let mut state = StoredState::empty(key());
    state
        .marks
        .insert("gone".into(), mark(MarkKind::Skimmed, Some("h")));
    let response = build_review_response(&state, false, &current(&[("a", Some("h"))]), None);
    assert_eq!(response.orphans.len(), 1);
    assert_eq!(response.orphans[0].path, "gone");
    assert_eq!(response.totals.files, 1);
    assert_eq!(response.totals.unviewed, 1);
    assert!(response.rollups.is_none());
}

#[test]
fn a_batch_stamps_hash_time_and_head_and_bumps_the_revision_once() {
    let mut state = StoredState::empty(key());
    let files = current(&[("a", Some("ha")), ("deleted", None)]);
    let ops = [
        ReviewStateOp::Mark {
            path: "a".into(),
            kind: MarkKind::Viewed,
        },
        ReviewStateOp::Mark {
            path: "deleted".into(),
            kind: MarkKind::Skimmed,
        },
    ];
    apply_review_ops(
        &mut state,
        &ops,
        &files,
        "2026-12-07T10:00:00Z",
        Some("head"),
    )
    .expect("ok");
    assert_eq!(state.revision, 1);
    assert_eq!(state.marks["a"].hash.as_deref(), Some("ha"));
    assert_eq!(state.marks["a"].head_at_mark.as_deref(), Some("head"));
    assert_eq!(state.marks["deleted"].hash, None);
    // A later `viewed` replaces `skimmed`; `clear` removes the mark; an empty batch is a no-op.
    let again = [ReviewStateOp::Mark {
        path: "deleted".into(),
        kind: MarkKind::Viewed,
    }];
    apply_review_ops(&mut state, &again, &files, "t", None).expect("ok");
    assert_eq!(state.marks["deleted"].kind, MarkKind::Viewed);
    apply_review_ops(
        &mut state,
        &[ReviewStateOp::Clear { path: "a".into() }],
        &files,
        "t",
        None,
    )
    .expect("ok");
    assert!(!state.marks.contains_key("a"));
    assert_eq!(state.revision, 3);
    apply_review_ops(&mut state, &[], &files, "t", None).expect("ok");
    assert_eq!(state.revision, 3);
}

#[test]
fn a_refused_batch_changes_nothing() {
    let mut state = StoredState::empty(key());
    let ops = [
        ReviewStateOp::Mark {
            path: "a".into(),
            kind: MarkKind::Viewed,
        },
        ReviewStateOp::Mark {
            path: "nope".into(),
            kind: MarkKind::Viewed,
        },
    ];
    let refused = apply_review_ops(&mut state, &ops, &current(&[("a", Some("h"))]), "t", None);
    assert_eq!(refused, Err(PathNotInChange("nope".into())));
    assert_eq!(state, StoredState::empty(key()));
}

#[test]
fn rollups_count_changed_entities_by_the_status_of_their_file() {
    let entity = |layer: &str, cell: &str, path: &str| ReviewedEntity {
        layer: layer.into(),
        cell: cell.into(),
        path: path.into(),
    };
    let statuses = [
        ("a.rs".to_string(), ReviewStatus::Viewed),
        ("b.rs".to_string(), ReviewStatus::Changed),
        ("c.rs".to_string(), ReviewStatus::Unviewed),
    ]
    .into_iter()
    .collect();
    let entities = [
        entity("domain", "review", "a.rs"),
        entity("domain", "review", "a.rs"),
        entity("domain", "tasks", "b.rs"),
        entity("api", "review", "c.rs"),
        entity("api", "review", "outside.rs"),
    ];
    let rollups = review_rollup(&entities, &statuses);
    assert_eq!(rollups.layers.len(), 2);
    assert_eq!(rollups.layers[1].layer, "domain");
    assert_eq!(
        rollups.layers[1].counts,
        ReviewCounts {
            total: 3,
            viewed: 2,
            changed: 1,
            ..Default::default()
        }
    );
    assert_eq!(rollups.cells.len(), 3);
    assert_eq!(
        rollups.cells[0].counts,
        ReviewCounts {
            total: 1,
            unviewed: 1,
            ..Default::default()
        }
    );
}

#[test]
fn the_shared_fixture_round_trips() {
    let response: ReviewStateResponse = serde_json::from_str(FIXTURE).expect("fixture parses");
    let statuses: Vec<ReviewStatus> = response.files.iter().map(|file| file.status).collect();
    for wanted in [
        ReviewStatus::Viewed,
        ReviewStatus::Skimmed,
        ReviewStatus::Changed,
        ReviewStatus::Unviewed,
    ] {
        assert!(statuses.contains(&wanted), "{wanted:?}");
    }
    assert!(!response.orphans.is_empty());
    let again = serde_json::to_value(&response).expect("serializes");
    assert_eq!(
        again,
        serde_json::from_str::<serde_json::Value>(FIXTURE).expect("json")
    );
}

#[test]
fn requests_reject_unknown_fields_and_a_client_hash() {
    let bad = r#"{ "ops": [{ "op": "mark", "path": "a", "kind": "viewed", "hash": "x" }] }"#;
    assert!(serde_json::from_str::<ReviewStateRequest>(bad).is_err());
    let extra = r#"{ "ops": [], "extra": 1 }"#;
    assert!(serde_json::from_str::<ReviewStateRequest>(extra).is_err());
    let ok = r#"{ "ifRevision": 7, "ops": [{ "op": "clear", "path": "a" }] }"#;
    assert_eq!(
        serde_json::from_str::<ReviewStateRequest>(ok)
            .expect("ok")
            .if_revision,
        Some(7)
    );
}

fn moved_state() -> StoredState {
    let mut state = StoredState::empty(key());
    state
        .marks
        .insert("src/a/s.ts".into(), mark(MarkKind::Viewed, Some("h1")));
    state
}

fn mv() -> Vec<FileMove> {
    vec![FileMove {
        from: "src/a/s.ts".into(),
        to: "src/b/s.ts".into(),
    }]
}

#[test]
fn a_mark_follows_an_exact_move_when_the_content_hash_is_equal() {
    let state = moved_state();
    let now = current(&[("src/b/s.ts", Some("h1"))]);
    let response = build_review_response_following(&state, false, &now, None, &mv());
    assert_eq!(response.files[0].status, ReviewStatus::Viewed);
    assert_eq!(response.files[0].moved_from.as_deref(), Some("src/a/s.ts"));
    assert_eq!(
        response.files[0].marked_at.as_deref(),
        Some("2026-12-07T09:00:00Z")
    );
    assert!(response.orphans.is_empty());
    assert!(
        state.marks.contains_key("src/a/s.ts"),
        "nothing is stored by a read"
    );
}

#[test]
fn a_moved_and_edited_file_does_not_inherit_the_mark() {
    let state = moved_state();
    let now = current(&[("src/b/s.ts", Some("h2"))]);
    let response = build_review_response_following(&state, false, &now, None, &mv());
    assert_eq!(response.files[0].status, ReviewStatus::Unviewed);
    assert_eq!(response.files[0].moved_from, None);
    assert_eq!(response.orphans.len(), 1);
}

#[test]
fn without_a_move_or_with_a_mark_on_the_new_path_nothing_is_carried() {
    let state = moved_state();
    let now = current(&[("src/b/s.ts", Some("h1"))]);
    let none = build_review_response_following(&state, false, &now, None, &[]);
    assert_eq!(none.files[0].status, ReviewStatus::Unviewed);
    assert_eq!(none.orphans.len(), 1);

    let mut own = moved_state();
    own.marks
        .insert("src/b/s.ts".into(), mark(MarkKind::Skimmed, Some("h1")));
    let kept = build_review_response_following(&own, false, &now, None, &mv());
    assert_eq!(kept.files[0].kind, Some(MarkKind::Skimmed));
    assert_eq!(kept.files[0].moved_from, None);
}

#[test]
fn a_deleted_old_path_is_the_shape_of_a_real_move_and_a_surviving_one_is_not() {
    let state = moved_state();
    let deleted = current(&[("src/a/s.ts", None), ("src/b/s.ts", Some("h1"))]);
    let moved = build_review_response_following(&state, false, &deleted, None, &mv());
    let new = moved
        .files
        .iter()
        .find(|f| f.path == "src/b/s.ts")
        .expect("new");
    assert_eq!(new.status, ReviewStatus::Viewed);

    let kept = current(&[("src/a/s.ts", Some("h3")), ("src/b/s.ts", Some("h1"))]);
    let copied = build_review_response_following(&state, false, &kept, None, &mv());
    let new = copied
        .files
        .iter()
        .find(|f| f.path == "src/b/s.ts")
        .expect("new");
    assert_eq!(new.status, ReviewStatus::Unviewed, "a copy is not a move");
}
