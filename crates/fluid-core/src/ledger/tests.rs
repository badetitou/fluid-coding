use super::*;
use crate::plugins::result_shapes::{
    Annotation, AnnotationKind, AnnotationSide, Confidence, Finding, FindingState, PluginFindings,
};
use crate::{ReviewState, ReviewStateFile, ReviewStatus, ReviewTotals};

const FIXTURE: &str = include_str!("../../../../fixtures/contracts/ledger.json");

fn record(id: &str, rule: &str, key: &str, verdict: Verdict) -> LedgerOp {
    LedgerOp::Record {
        finding_id: id.into(),
        rule: rule.into(),
        repeat_key: key.into(),
        verdict,
    }
}

fn apply(ledger: &mut StoredLedger, ops: Vec<LedgerOp>) -> Result<(), LedgerOpError> {
    let request = LedgerRequest {
        if_revision: None,
        ops,
    };
    apply_ledger_ops(ledger, &request, "2026-12-07T09:00:00Z")
}

fn finding(id: &str, path: &str, rule: &str, key: &str) -> Finding {
    Finding {
        annotation: Annotation {
            id: id.into(),
            path: path.into(),
            side: AnnotationSide::New,
            line: 1,
            end_line: None,
            kind: AnnotationKind::Chip,
            label: "label".into(),
            detail: None,
            fold_reason: None,
            confidence: Confidence::Likely,
            approximate: false,
            source: "agent".into(),
        },
        rule: rule.into(),
        rule_summary: "summary".into(),
        state: FindingState::Grounded,
        repeat_key: key.into(),
    }
}

fn answer(findings: Vec<Finding>) -> PluginFindings {
    let total = findings.len() as u32;
    PluginFindings {
        view: "findings".into(),
        scope: "scope".into(),
        shown: total,
        total,
        rules: vec![],
        findings,
        dropped: None,
    }
}

fn review(statuses: &[(&str, ReviewStatus)]) -> ReviewState {
    ReviewState {
        revision: 1,
        totals: ReviewTotals::default(),
        files: statuses
            .iter()
            .map(|(path, status)| ReviewStateFile {
                path: (*path).into(),
                status: *status,
            })
            .collect(),
    }
}

#[test]
fn recording_replaces_the_verdict_and_bumps_the_revision_once() {
    let mut ledger = StoredLedger::empty();
    apply(
        &mut ledger,
        vec![
            record("f1", "a.r", "k", Verdict::NotUseful),
            record("f1", "a.r", "k", Verdict::Useful),
        ],
    )
    .expect("applies");
    assert_eq!(ledger.revision, 1);
    assert_eq!(ledger.entries["f1"].verdict, Verdict::Useful);
    apply(&mut ledger, vec![]).expect("empty is fine");
    assert_eq!(ledger.revision, 1);
    apply(
        &mut ledger,
        vec![LedgerOp::Clear {
            finding_id: "f1".into(),
        }],
    )
    .expect("clear");
    assert!(ledger.entries.is_empty());
}

#[test]
fn a_refused_op_changes_nothing() {
    let mut ledger = StoredLedger::empty();
    let error = apply(
        &mut ledger,
        vec![
            LedgerOp::SetBlindFirst { on: true },
            record("f1", "", "k", Verdict::Useful),
        ],
    )
    .expect_err("empty rule");
    assert_eq!(error, LedgerOpError::Empty("rule"));
    assert_eq!(ledger, StoredLedger::empty());
}

#[test]
fn probation_needs_enough_verdicts_and_a_high_not_useful_share() {
    assert_eq!(rule_feedback("r", 0, 4, 0).probation, Probation::Active);
    let feedback = rule_feedback("r", 2, 3, 0);
    assert_eq!(feedback.probation, Probation::Probation, "3 of 5 is 60%");
    assert!(feedback.reason.is_some_and(|why| why.contains("3 of 5")));
    assert_eq!(rule_feedback("r", 3, 2, 0).probation, Probation::Active);
    // "Not a problem" does not push a rule towards probation.
    let harmless = rule_feedback("r", 0, 1, 9);
    assert_eq!(harmless.probation, Probation::Active);
    assert!((harmless.not_useful_rate - 0.1).abs() < 1e-9);
    assert_eq!(rule_feedback("r", 0, 0, 0).not_useful_rate, 0.0);
}

#[test]
fn blind_first_withholds_until_the_file_is_marked_and_counts_what_it_hides() {
    let mut ledger = StoredLedger::empty();
    let findings = answer(vec![
        finding("1", "a.rs", "x.r", "k1"),
        finding("2", "b.rs", "x.r", "k2"),
        finding("3", "b.rs", "x.r", "k3"),
        finding("4", "c.rs", "x.r", "k4"),
    ]);
    let marks = review(&[
        ("a.rs", ReviewStatus::Viewed),
        ("b.rs", ReviewStatus::Unviewed),
        ("c.rs", ReviewStatus::Changed),
    ]);
    let off = ledger_view(&findings, &ledger, Some(&marks));
    assert_eq!((off.shown, off.total, off.withheld.len()), (4, 4, 0));
    ledger.blind_first = true;
    let on = ledger_view(&findings, &ledger, Some(&marks));
    assert_eq!(on.findings.len(), 1);
    assert_eq!(on.findings[0].annotation.id, "1");
    assert_eq!(on.withheld.len(), 2);
    assert_eq!(
        (on.withheld[0].path.as_str(), on.withheld[0].count),
        ("b.rs", 2)
    );
    let none = ledger_view(&findings, &ledger, None);
    assert_eq!(none.shown, 0, "no review means no marks");
}

#[test]
fn a_dismissed_repeat_key_hides_its_findings_but_counts_them() {
    let mut ledger = StoredLedger::empty();
    apply(
        &mut ledger,
        vec![
            record("old", "x.r", "same", Verdict::NotAProblem),
            record("kept", "x.r", "useful-key", Verdict::Useful),
        ],
    )
    .expect("applies");
    let findings = answer(vec![
        finding("1", "a.rs", "x.r", "same"),
        finding("2", "b.rs", "x.r", "same"),
        finding("3", "b.rs", "x.r", "useful-key"),
    ]);
    let view = ledger_view(&findings, &ledger, None);
    assert_eq!(view.dismissed, 2);
    assert_eq!(view.shown, 1);
}

#[test]
fn a_rule_on_probation_collapses_with_its_reason_and_other_rules_stay() {
    let mut ledger = StoredLedger::empty();
    let ops = (0..5)
        .map(|n| {
            record(
                &format!("v{n}"),
                "bad.rule",
                &format!("v{n}"),
                Verdict::NotUseful,
            )
        })
        .collect();
    apply(&mut ledger, ops).expect("applies");
    let findings = answer(vec![
        finding("1", "a.rs", "bad.rule", "n1"),
        finding("2", "a.rs", "good.rule", "n2"),
    ]);
    let view = ledger_view(&findings, &ledger, None);
    assert_eq!(view.findings.len(), 1);
    assert_eq!(view.total, 2);
    let bad = view
        .rules
        .iter()
        .find(|r| r.count.rule == "bad.rule")
        .expect("bad");
    assert_eq!((bad.count.shown, bad.count.total), (0, 1));
    assert!(bad.collapsed_reason.is_some());
    let good = view
        .rules
        .iter()
        .find(|r| r.count.rule == "good.rule")
        .expect("good");
    assert!(good.collapsed_reason.is_none());
}

#[test]
fn only_the_top_findings_per_rule_are_listed_and_the_rest_are_counted() {
    let many = (0..45)
        .map(|n| finding(&format!("f{n:02}"), "a.rs", "x.r", &format!("k{n}")))
        .collect();
    let view = ledger_view(&answer(many), &StoredLedger::empty(), None);
    assert_eq!(view.shown, 30);
    assert_eq!(view.total, 45);
    assert_eq!(view.findings[0].annotation.id, "f00");
    assert_eq!(view.findings[29].annotation.id, "f29");
    assert_eq!(
        (view.rules[0].count.shown, view.rules[0].count.total),
        (30, 45)
    );
}

#[test]
fn the_shared_fixture_round_trips() {
    let value: serde_json::Value = serde_json::from_str(FIXTURE).expect("json");
    let ledger: LedgerResponse = serde_json::from_value(value["ledger"].clone()).expect("ledger");
    assert_eq!(
        serde_json::to_value(&ledger).expect("value"),
        value["ledger"]
    );
    let view: LedgerFindings = serde_json::from_value(value["view"].clone()).expect("view");
    assert_eq!(serde_json::to_value(&view).expect("value"), value["view"]);
    // The fixture's probation numbers are what the rules derive.
    assert_eq!(ledger.rules[0], rule_feedback("agent.style", 1, 4, 0));
}

#[test]
fn the_request_refuses_unknown_fields() {
    let ok = r#"{"ifRevision":2,"ops":[{"op":"setBlindFirst","on":true},
        {"op":"record","findingId":"f","rule":"r","repeatKey":"k","verdict":"notAProblem"}]}"#;
    let request: LedgerRequest = serde_json::from_str(ok).expect("parses");
    assert_eq!(request.ops.len(), 2);
    let bad = r#"{"ops":[{"op":"clear","findingId":"f","at":"now"}]}"#;
    assert!(serde_json::from_str::<LedgerRequest>(bad).is_err());
}

#[test]
fn the_producer_total_is_kept_when_it_already_cut_the_list() {
    let mut findings = answer(vec![
        finding("1", "a.rs", "x.r", "k1"),
        finding("2", "a.rs", "x.r", "k2"),
    ]);
    findings.rules = vec![fluid_core_rule_count("x.r", 2, 40)];
    let view = ledger_view(&findings, &StoredLedger::empty(), None);
    assert_eq!(
        (view.rules[0].count.shown, view.rules[0].count.total),
        (2, 40)
    );
    assert_eq!(view.total, 40);
    // A finding the ledger dismisses leaves the kept count, not the producer's cut.
    let mut ledger = StoredLedger::empty();
    apply(
        &mut ledger,
        vec![record("old", "x.r", "k1", Verdict::NotUseful)],
    )
    .expect("applies");
    let view = ledger_view(&findings, &ledger, None);
    assert_eq!(view.rules[0].count.total, 39);
}

fn fluid_core_rule_count(
    rule: &str,
    shown: u32,
    total: u32,
) -> crate::plugins::result_shapes::RuleCount {
    crate::plugins::result_shapes::RuleCount {
        rule: rule.into(),
        shown,
        total,
    }
}

#[test]
fn a_collapsed_rule_shows_a_sample_and_clear_rule_lifts_probation() {
    let mut ledger = StoredLedger::empty();
    let ops = (0..5)
        .map(|n| {
            record(
                &format!("v{n}"),
                "bad.rule",
                &format!("v{n}"),
                Verdict::NotUseful,
            )
        })
        .collect();
    apply(&mut ledger, ops).expect("applies");
    let findings = answer(
        (0..5)
            .map(|n| finding(&format!("{n}"), "a.rs", "bad.rule", &format!("n{n}")))
            .collect(),
    );
    let view = ledger_view(&findings, &ledger, None);
    assert_eq!(view.rules[0].sample.len(), 3);
    assert_eq!(view.shown, 0);
    apply(
        &mut ledger,
        vec![LedgerOp::ClearRule {
            rule: "bad.rule".into(),
        }],
    )
    .expect("clears");
    assert!(ledger.entries.is_empty());
    let view = ledger_view(&findings, &ledger, None);
    assert!(view.rules[0].sample.is_empty());
    assert_eq!(view.shown, 5);
}

#[test]
fn dismissal_is_scoped_to_the_rule_and_a_newer_useful_overrides_it() {
    let mut ledger = StoredLedger::empty();
    let at = |ledger: &mut StoredLedger, id: &str, rule: &str, verdict, when: &str| {
        apply_ledger_ops(
            ledger,
            &LedgerRequest {
                if_revision: None,
                ops: vec![record(id, rule, "same", verdict)],
            },
            when,
        )
        .expect("applies");
    };
    at(
        &mut ledger,
        "d1",
        "x.r",
        Verdict::NotUseful,
        "2026-12-07T09:00:00Z",
    );
    let findings = answer(vec![
        finding("1", "a.rs", "x.r", "same"),
        finding("2", "a.rs", "other.r", "same"),
    ]);
    let view = ledger_view(&findings, &ledger, None);
    assert_eq!(view.dismissed, 1, "the other rule's finding stays");
    assert_eq!(view.findings[0].rule, "other.r");
    assert_eq!(view.dismissed_keys.len(), 1);
    assert_eq!(view.dismissed_keys[0].finding_ids, vec!["d1".to_string()]);
    assert_eq!(view.dismissed_keys[0].repeat_key, "same");
    at(
        &mut ledger,
        "u1",
        "x.r",
        Verdict::Useful,
        "2026-12-07T10:00:00Z",
    );
    let view = ledger_view(&findings, &ledger, None);
    assert_eq!((view.dismissed, view.shown), (0, 2));
    assert!(view.dismissed_keys.is_empty());
    // A newer dismissal wins over an older useful.
    at(
        &mut ledger,
        "d2",
        "x.r",
        Verdict::NotAProblem,
        "2026-12-07T11:00:00Z",
    );
    assert_eq!(ledger_view(&findings, &ledger, None).dismissed, 1);
}

#[test]
fn the_entry_count_is_bounded_and_a_refused_request_changes_nothing() {
    let mut ledger = StoredLedger::empty();
    let ops = (0..=MAX_LEDGER_ENTRIES)
        .map(|n| record(&format!("f{n}"), "r", "k", Verdict::Useful))
        .collect();
    let error = apply(&mut ledger, ops).expect_err("too many");
    assert_eq!(error, LedgerOpError::TooMany(MAX_LEDGER_ENTRIES));
    assert_eq!(ledger, StoredLedger::empty());
}
