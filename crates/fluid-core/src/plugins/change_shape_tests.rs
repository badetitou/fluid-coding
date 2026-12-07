use super::change_shape::*;
use crate::{
    ReviewState, ReviewStateFile, ReviewStatus, ReviewTotals, ReviewedEntity, StructureLayer,
};

const VIEWS: &str = include_str!("../../../../fixtures/contracts/plugin-result-views.json");

fn entity(layer: &str, cell: &str, path: &str) -> ReviewedEntity {
    ReviewedEntity {
        layer: layer.into(),
        cell: cell.into(),
        path: path.into(),
    }
}

fn layers() -> Vec<StructureLayer> {
    ["domain", "application"]
        .iter()
        .enumerate()
        .map(|(order, id)| StructureLayer {
            id: (*id).into(),
            label: id.to_uppercase(),
            order: order as u32,
        })
        .collect()
}

fn review(files: &[(&str, ReviewStatus)]) -> ReviewState {
    ReviewState {
        revision: 1,
        totals: ReviewTotals::default(),
        files: files
            .iter()
            .map(|(path, status)| ReviewStateFile {
                path: (*path).into(),
                status: *status,
            })
            .collect(),
    }
}

/// The review of every file, alternating statuses, so the progress counts are not all one status.
fn review_of(entities: &[ReviewedEntity]) -> ReviewState {
    let mut paths: Vec<&str> = entities.iter().map(|e| e.path.as_str()).collect();
    paths.sort();
    paths.dedup();
    let statuses = [
        ReviewStatus::Viewed,
        ReviewStatus::Unviewed,
        ReviewStatus::Skimmed,
        ReviewStatus::Changed,
    ];
    let files: Vec<_> = paths
        .iter()
        .enumerate()
        .map(|(i, path)| (*path, statuses[i % 4]))
        .collect();
    review(&files)
}

#[test]
fn a_file_goes_to_the_cell_owning_most_of_its_entities_ties_to_the_first_id() {
    let entities = [
        entity("domain", "b", "x.rs"),
        entity("domain", "b", "x.rs"),
        entity("domain", "a", "x.rs"),
        entity("domain", "b", "tie.rs"),
        entity("domain", "a", "tie.rs"),
    ];
    let shape = change_shape(&entities, &[], 2, &layers(), None, "scope");
    let cells = &shape.layers[0].cells;
    let of = |id: &str| cells.iter().find(|c| c.id == id).expect("cell");
    assert_eq!(of("domain:b").files[0].path, "x.rs");
    assert_eq!(
        of("domain:b").files[0].entities,
        3,
        "the file's total across cells, not the cell's share"
    );
    assert_eq!(of("domain:a").files[0].path, "tie.rs");
    assert_eq!(shape.counts.files, 2);
    assert_eq!(shape.counts.entities, 5);
    assert_eq!(of("domain:a").counts.entities, 2);
    assert!(shape.progress.is_none(), "no review, no progress");
    assert!(cells.iter().all(|c| c.progress.is_none()));
}

#[test]
fn progress_adds_up_per_cell_layer_and_total_for_files_and_entities() {
    let entities = [
        entity("domain", "a", "a.rs"),
        entity("domain", "a", "a.rs"),
        entity("domain", "b", "b.rs"),
        entity("application", "c", "c.rs"),
        entity(UNPLACED, UNPLACED, "u.rs"),
    ];
    let state = review(&[
        ("a.rs", ReviewStatus::Viewed),
        ("b.rs", ReviewStatus::Changed),
        ("c.rs", ReviewStatus::Skimmed),
    ]);
    let shape = change_shape(&entities, &[], 4, &layers(), Some(&state), "scope");
    let ids: Vec<_> = shape.layers.iter().map(|l| l.id.as_str()).collect();
    assert_eq!(ids, ["domain", "application", "unplaced"], "unplaced last");
    let top = shape.progress.expect("progress");
    assert_eq!((top.files.total, top.entities.total), (4, 5));
    assert_eq!((top.entities.viewed, top.entities.unviewed), (2, 1));
    let domain = &shape.layers[0];
    let p = domain.progress.expect("layer progress");
    assert_eq!((p.files.viewed, p.files.changed, p.files.total), (1, 1, 2));
    assert_eq!(domain.cells[0].id, "domain:a", "ties go by id");
    for cell in &domain.cells {
        let p = cell.progress.expect("cell progress");
        assert_eq!(p.files.total, cell.counts.files);
        assert_eq!(p.entities.total, cell.counts.entities);
    }
}

#[test]
fn delete_only_files_and_files_without_a_placed_entity_are_counted_apart() {
    let deleted: Vec<String> = (0..250).map(|i| format!("old/{i:03}.rs")).collect();
    let entities = [entity("domain", "a", "a.rs")];
    // 250 deleted-only, 1 in a cell, 3 with added lines but no placed entity.
    let shape = change_shape(&entities, &deleted, 254, &layers(), None, "scope");
    assert_eq!(shape.deleted_shown, Some(200));
    assert_eq!(shape.deleted_total, Some(250));
    assert_eq!(shape.unplaced_files, Some(3));
    assert_eq!(shape.counts.files, 1, "deleted-only files are in no cell");
    let json = serde_json::to_value(&shape).expect("json");
    assert_eq!(json["view"], "groups");
    assert_eq!(json["deletedTotal"], 250);
}

/// The sample of `plugin-result-views.json` is this function's output: regenerate the case from it.
fn sample() -> serde_json::Value {
    let entities = [
        entity("domain", "session", "src/session/a.ts"),
        entity("domain", "session", "src/session/a.ts"),
        entity("domain", "session", "src/session/b.ts"),
        entity("application", "api", "src/api/c.ts"),
    ];
    let state = review(&[
        ("src/session/a.ts", ReviewStatus::Viewed),
        ("src/session/b.ts", ReviewStatus::Unviewed),
        ("src/api/c.ts", ReviewStatus::Changed),
    ]);
    let deleted = ["src/old/store.ts".to_string()];
    let shape = change_shape(
        &entities,
        &deleted,
        5,
        &layers(),
        Some(&state),
        "changed entities against main",
    );
    serde_json::to_value(shape).expect("json")
}

#[test]
fn the_fixture_sample_is_what_change_shape_produces() {
    let fixture: serde_json::Value = serde_json::from_str(VIEWS).expect("fixture json");
    let case = fixture["cases"]
        .as_array()
        .expect("cases")
        .iter()
        .find(|case| case["name"] == "groups from change shape with delete-only files")
        .unwrap_or_else(|| panic!("add this case:\n{}", sample()));
    assert_eq!(case["shape"], "groups");
    assert_eq!(case["data"], sample());
}

fn many(files: usize, cells: usize, layer_count: usize) -> Vec<ReviewedEntity> {
    let mut out = Vec::new();
    for file in 0..files {
        let layer = format!("layer{:02}", file % layer_count);
        let cell = format!("cell{:03}", file % cells);
        for _ in 0..3 {
            out.push(entity(&layer, &cell, &format!("f/{file}.rs")));
        }
    }
    out
}

fn assert_caps(shape: &super::PluginGroups, files: u32, entities: u32) {
    let cells: usize = shape.layers.iter().map(|l| l.cells.len()).sum();
    assert!(shape.layers.len() <= GROUP_LAYERS);
    assert!(cells <= GROUP_CELLS, "{cells}");
    assert_eq!(shape.counts.files, files, "totals count what is cut");
    assert_eq!(shape.counts.entities, entities);
    for layer in &shape.layers {
        assert_eq!(layer.cells_shown as usize, layer.cells.len());
        for cell in &layer.cells {
            assert!(cell.files.len() <= GROUP_FILES);
            assert_eq!(cell.files_shown as usize, cell.files.len());
        }
    }
    let bytes = serde_json::to_vec(shape).expect("json").len();
    assert!(bytes < 1024 * 1024, "{bytes} bytes");
}

#[test]
fn a_cell_over_two_hundred_files_lists_the_first_and_counts_all() {
    let entities = many(1000, 1, 1);
    let shape = change_shape(&entities, &[], 1000, &layers(), None, "scope");
    assert_caps(&shape, 1000, 3000);
    let cell = &shape.layers[0].cells[0];
    assert_eq!((cell.files_shown, cell.files_total), (200, 1000));
    assert_eq!(cell.counts.files, 1000);
}

#[test]
fn more_than_twenty_layers_cut_the_layers_and_count_them() {
    let entities = many(1000, 100, 30);
    let shape = change_shape(&entities, &[], 1000, &layers(), None, "scope");
    assert_caps(&shape, 1000, 3000);
    assert_eq!((shape.layers.len(), shape.layers_total), (20, 30));
}

#[test]
fn a_thousand_files_over_seven_hundred_cells_are_cut_and_counted() {
    let entities = many(1000, 700, 2);
    let shape = change_shape(
        &entities,
        &[],
        1000,
        &layers(),
        Some(&review_of(&entities)),
        "s",
    );
    assert_caps(&shape, 1000, 3000);
    let cells: usize = shape.layers.iter().map(|l| l.cells.len()).sum();
    let total: u32 = shape.layers.iter().map(|l| l.cells_total).sum();
    assert!(
        total as usize > cells,
        "the cut is counted: {cells} of {total}"
    );
}

/// Measurement of the AC 4 budget (< 10 ms for 1,000 changed files), with and without a review.
/// Run: `cargo test -p fluid-core --release change_shape_timing -- --ignored --nocapture`.
#[test]
#[ignore = "release timing measurement"]
fn change_shape_timing_for_a_thousand_files() {
    let layers = layers();
    for (name, files, cells, layer_count) in [
        ("1000 files, 700 cells", 1000, 700, 2),
        ("1000 files, 1 cell", 1000, 1, 1),
        ("1000 files, 30 layers", 1000, 100, 30),
    ] {
        let entities = many(files, cells, layer_count);
        let state = review_of(&entities);
        for (label, review) in [("no review", None), ("review", Some(&state))] {
            let started = std::time::Instant::now();
            let shape = change_shape(&entities, &[], files as u32, &layers, review, "s");
            let took = started.elapsed();
            let bytes = serde_json::to_vec(&shape).expect("json").len();
            eprintln!("change_shape_timing: {name}, {label}: {took:?}, {bytes} bytes");
        }
    }
}
