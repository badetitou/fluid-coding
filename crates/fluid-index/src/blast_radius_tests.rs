//! Blast Radius over hand-built Models: counts, unviewed, approximate labelling, cuts and a budget.

use fluid_core::{
    ReviewState, ReviewStateFile, ReviewStatus, ReviewTotals, StructureImpact,
    StructureImpactedCell, StructureReached,
    plugins::{AnnotationKind, Confidence},
};
use model_factory::core::{EntityId, EntityKind, ModelBuilder, Provenance, Range, RelationKind};

use crate::{MAX_CHIP_BYTES, MAX_CHIPS, MAX_CHIPS_PER_FILE, MAX_PER_ENTITY, blast_radius};

struct Built(ModelBuilder);

impl Built {
    fn new() -> Self {
        Self(ModelBuilder::new())
    }

    fn function(&mut self, name: &str, file: &str) -> EntityId {
        let id = self.0.entity(name, EntityKind::Function, name);
        self.0.set_source(id, file, Range::new(4, 0, 9, 0), None);
        id
    }

    fn calls(&mut self, from: EntityId, to: EntityId, provenance: Provenance) {
        self.0.relate(&RelationKind::Calls, from, to, provenance);
    }
}

fn impact(changed: &[&str], reached: &[(&str, &str)], total: u32) -> StructureImpact {
    StructureImpact {
        base: "HEAD".into(),
        changed_files: 1,
        deleted_files: Vec::new(),
        changed_entities: changed.iter().map(|k| k.to_string()).collect(),
        changed_cells: Vec::new(),
        impacted_cells: Vec::new(),
        reached: reached
            .iter()
            .map(|(key, cell)| StructureReached {
                key: key.to_string(),
                name: key.to_string(),
                cell: cell.to_string(),
                distance: 1,
            })
            .collect(),
        reached_total: total,
        unplaced_keys: Vec::new(),
    }
}

fn review(files: &[(&str, ReviewStatus)]) -> ReviewState {
    ReviewState {
        revision: 1,
        totals: ReviewTotals::default(),
        files: files
            .iter()
            .map(|(path, status)| ReviewStateFile {
                path: path.to_string(),
                status: *status,
            })
            .collect(),
    }
}

#[test]
fn a_chip_counts_what_reaches_the_entity_and_never_claims_exactness() {
    let mut built = Built::new();
    let (target, a, b, c) = (
        built.function("target", "src/t.ts"),
        built.function("a", "src/a.ts"),
        built.function("b", "src/b.ts"),
        built.function("c", "src/c.ts"),
    );
    built.calls(a, target, Provenance::Frontend);
    built.calls(b, a, Provenance::Frontend);
    built.calls(c, b, Provenance::Frontend);
    let model = built.0.build();
    let out = blast_radius(&model, &impact(&["target"], &[("a", "domain:x")], 1), None);
    let chip = &out.annotations[0];
    assert_eq!(chip.label, "3 reached (approximate)", "depth 3 reaches c");
    assert_eq!((chip.path.as_str(), chip.line), ("src/t.ts", 5));
    assert!(chip.approximate);
    assert_ne!(chip.confidence, Confidence::Exact);
    assert_eq!(chip.kind, AnnotationKind::Chip);
    assert!(out.scope.contains("approximate"));
    assert!(out.scope.contains("Structure reached 1 entities"));
}

#[test]
fn nothing_found_is_none_found_and_unknown_never_safe() {
    let mut built = Built::new();
    built.function("lonely", "src/l.ts");
    let model = built.0.build();
    let out = blast_radius(&model, &impact(&["lonely"], &[], 0), None);
    let chip = &out.annotations[0];
    assert!(chip.label.starts_with("none found"));
    let text = format!("{} {:?}", chip.label, chip.detail).to_lowercase();
    assert!(!text.contains("no callers") && !text.contains("is safe"));
    assert!(text.contains("unknown"));
}

#[test]
fn unviewed_counts_callers_in_files_not_yet_viewed() {
    let mut built = Built::new();
    let target = built.function("target", "src/t.ts");
    let seen = built.function("seen", "src/seen.ts");
    let fresh = built.function("fresh", "src/fresh.ts");
    built.calls(seen, target, Provenance::Frontend);
    built.calls(fresh, target, Provenance::Frontend);
    let model = built.0.build();
    let state = review(&[("src/seen.ts", ReviewStatus::Viewed)]);
    let out = blast_radius(&model, &impact(&["target"], &[], 2), Some(&state));
    assert_eq!(
        out.annotations[0].label, "2 reached, 0 unviewed, 1 outside the review (approximate)",
        "a caller file the review does not list can never be viewed in it"
    );
    let state = review(&[
        ("src/seen.ts", ReviewStatus::Viewed),
        ("src/fresh.ts", ReviewStatus::Unviewed),
    ]);
    let out = blast_radius(&model, &impact(&["target"], &[], 2), Some(&state));
    assert_eq!(
        out.annotations[0].label,
        "2 reached, 1 unviewed (approximate)"
    );
    let plain = blast_radius(&model, &impact(&["target"], &[], 2), None);
    assert!(!plain.annotations[0].label.contains("unviewed"));
}

#[test]
fn name_matched_edges_lower_the_confidence() {
    let mut built = Built::new();
    let target = built.function("target", "src/t.ts");
    let guess = built.function("guess", "src/g.ts");
    built.calls(guess, target, Provenance::TreeSitter);
    let model = built.0.build();
    let out = blast_radius(&model, &impact(&["target"], &[], 1), None);
    assert_eq!(out.annotations[0].confidence, Confidence::Low);
}

#[test]
fn a_cut_reached_list_says_n_of_m_and_many_cells_aggregate_by_layer() {
    let mut built = Built::new();
    let target = built.function("target", "src/t.ts");
    let user = built.function("user", "src/u.ts");
    built.calls(user, target, Provenance::Frontend);
    let model = built.0.build();
    let mut change = impact(&["target"], &[("user", "domain:billing")], 1_840);
    change.impacted_cells = (0..101)
        .map(|n| StructureImpactedCell {
            id: format!("domain:cell{n}"),
            distance: 1,
        })
        .collect();
    let out = blast_radius(&model, &change, None);
    assert!(
        out.scope.contains("reached 1840 entities and listed 1"),
        "{}",
        out.scope
    );
    assert!(
        out.scope
            .contains("101 impacted cells, by layer (domain 101)"),
        "{}",
        out.scope
    );
    assert!(
        out.annotations[0]
            .detail
            .as_deref()
            .is_some_and(|d| d.contains("by layer (of the 1 listed for the change): domain 1"))
    );
}

#[test]
fn the_most_unviewed_chip_comes_first_and_the_cut_is_counted() {
    let mut built = Built::new();
    let (quiet, loud) = (
        built.function("quiet", "src/q.ts"),
        built.function("loud", "src/l.ts"),
    );
    let caller = built.function("caller", "src/c.ts");
    built.calls(caller, loud, Provenance::Frontend);
    let _ = quiet;
    let model = built.0.build();
    let state = review(&[]);
    let out = blast_radius(&model, &impact(&["quiet", "loud"], &[], 1), Some(&state));
    assert_eq!(out.annotations[0].path, "src/l.ts");
    assert_eq!((out.shown, out.total), (2, 2));
}

#[test]
fn the_walk_stops_at_the_per_entity_cap_and_says_so() {
    let mut built = Built::new();
    let target = built.function("target", "src/t.ts");
    for n in 0..MAX_PER_ENTITY + 50 {
        let caller = built.function(&format!("c{n}"), "src/c.ts");
        built.calls(caller, target, Provenance::Frontend);
    }
    let model = built.0.build();
    let out = blast_radius(&model, &impact(&["target"], &[], 250), None);
    let chip = &out.annotations[0];
    assert_eq!(chip.label, "200+ reached (approximate)");
    assert_eq!(chip.confidence, Confidence::Low);
    assert!(out.scope.contains("stops at 200 entities"), "{}", out.scope);
    assert!(out.scope.contains("\"200+\" means cut"));
}

#[test]
fn changed_callers_are_not_counted_and_the_scope_says_so() {
    let mut built = Built::new();
    let (target, other) = (
        built.function("target", "src/t.ts"),
        built.function("other", "src/o.ts"),
    );
    built.calls(other, target, Provenance::Frontend);
    let model = built.0.build();
    let out = blast_radius(&model, &impact(&["target", "other"], &[], 0), None);
    let chip = out
        .annotations
        .iter()
        .find(|c| c.path == "src/t.ts")
        .expect("chip");
    assert!(chip.label.starts_with("none found"));
    assert!(
        out.scope
            .contains("changed entities are not counted as reaching")
    );
}

#[test]
fn the_per_file_cap_cuts_chips_and_the_scope_counts_them() {
    let mut built = Built::new();
    let names: Vec<String> = (0..MAX_CHIPS_PER_FILE + 5)
        .map(|n| format!("e{n}"))
        .collect();
    for name in &names {
        built.function(name, "src/big.ts");
    }
    let model = built.0.build();
    let keys: Vec<&str> = names.iter().map(String::as_str).collect();
    let out = blast_radius(&model, &impact(&keys, &[], 0), None);
    assert_eq!((out.shown, out.total), (200, 205));
    assert!(
        out.scope.contains("showing 200 of 205 chips, 5 cut"),
        "{}",
        out.scope
    );
}

#[test]
fn the_chip_count_cap_keeps_shown_under_total() {
    let mut built = Built::new();
    let names: Vec<String> = (0..MAX_CHIPS + 10).map(|n| format!("e{n}")).collect();
    for (n, name) in names.iter().enumerate() {
        built.function(name, &format!("src/f{n}.ts"));
    }
    let model = built.0.build();
    let keys: Vec<&str> = names.iter().map(String::as_str).collect();
    let out = blast_radius(&model, &impact(&keys, &[], 0), None);
    assert_eq!(out.shown as usize, MAX_CHIPS);
    assert_eq!(out.total as usize, MAX_CHIPS + 10);
    assert!(out.shown < out.total);
}

#[test]
fn the_worst_case_answer_stays_under_one_mebibyte() {
    let mut built = Built::new();
    let mut keys = Vec::new();
    for n in 0..MAX_CHIPS + 500 {
        let name = format!("a_rather_long_entity_name_{n:05}_{}", "x".repeat(40));
        let file = format!("src/some/deeply/nested/directory/layout/module_{n:05}.ts");
        let id = built.function(&name, &file);
        for c in 0..5 {
            let caller = built.function(
                &format!("caller_with_a_long_name_{c}_{}", "y".repeat(40)),
                &file,
            );
            built.calls(caller, id, Provenance::TreeSitter);
        }
        keys.push(name);
    }
    let model = built.0.build();
    let names: Vec<&str> = keys.iter().map(String::as_str).collect();
    let out = blast_radius(&model, &impact(&names, &[], 100_000), Some(&review(&[])));
    let size = serde_json::to_string(&out).expect("json").len();
    assert!(size < 1024 * 1024, "{size} bytes");
    assert!(size < MAX_CHIP_BYTES * 2);
}

/// The shared fixture case: the web's zod schema parses exactly this output.
const VIEWS: &str = include_str!("../../../fixtures/contracts/plugin-result-views.json");

#[test]
fn the_output_is_the_shared_fixture_case_the_zod_schema_accepts() {
    let mut built = Built::new();
    let target = built.function("rotate", "src/session/rotate.ts");
    let seen = built.function("login", "src/login.ts");
    let fresh = built.function("sweep", "src/jobs/sweep.ts");
    built.calls(seen, target, Provenance::TreeSitter);
    built.calls(fresh, target, Provenance::Frontend);
    let model = built.0.build();
    let state = review(&[("src/login.ts", ReviewStatus::Viewed)]);
    let out = blast_radius(
        &model,
        &impact(
            &["rotate"],
            &[("login", "domain:auth"), ("sweep", "domain:jobs")],
            2,
        ),
        Some(&state),
    );
    let fixture: serde_json::Value = serde_json::from_str(VIEWS).expect("fixture");
    let case = fixture["cases"]
        .as_array()
        .expect("cases")
        .iter()
        .find(|case| case["name"] == "annotations from blast radius")
        .expect("case");
    assert_eq!(case["shape"], "annotations");
    assert_eq!(
        serde_json::to_value(&out).expect("value"),
        case["data"],
        "{}",
        serde_json::to_string_pretty(&out).expect("json")
    );
}

/// Budget: a 1,000-file change (3 changed entities per file, each reached by 5) stays under 100 ms in
/// release. Run with `cargo test -p fluid-index --release blast_radius_timing -- --ignored --nocapture`.
#[test]
#[ignore = "timing, run in release"]
fn blast_radius_timing_for_a_thousand_files() {
    let mut built = Built::new();
    let hub = built.function("hub", "src/hub.ts");
    let mut keys = Vec::new();
    for file in 0..1_000 {
        for entity in 0..3 {
            let name = format!("f{file}e{entity}");
            let id = built.function(&name, &format!("src/f{file}.ts"));
            for caller in 0..5 {
                let user = built.function(&format!("{name}c{caller}"), "src/users.ts");
                built.calls(user, id, Provenance::Frontend);
                built.calls(user, hub, Provenance::TreeSitter);
            }
            built.calls(hub, id, Provenance::TreeSitter);
            keys.push(name);
        }
    }
    let model = built.0.build();
    let names: Vec<&str> = keys.iter().map(String::as_str).collect();
    let change = impact(&names, &[], 15_000);
    let state = review(&[]);
    let started = std::time::Instant::now();
    let out = blast_radius(&model, &change, Some(&state));
    let elapsed = started.elapsed();
    println!(
        "blast radius: {} chips of {} in {elapsed:?}, {} bytes",
        out.shown,
        out.total,
        serde_json::to_string(&out).map(|s| s.len()).unwrap_or(0)
    );
    assert_eq!(out.total, 3_000);
    assert!(out.shown as usize <= MAX_CHIPS);
    assert!(elapsed.as_millis() < if cfg!(debug_assertions) { 3_000 } else { 100 });
}
