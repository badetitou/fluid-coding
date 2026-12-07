use super::change_shape::*;
use crate::{
    ReviewState, ReviewStateFile, ReviewStatus, ReviewTotals, ReviewedEntity, StructureLayer,
};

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

#[test]
fn a_file_goes_to_the_cell_owning_most_of_its_entities_ties_to_the_first_id() {
    let entities = [
        entity("domain", "b", "x.rs"),
        entity("domain", "b", "x.rs"),
        entity("domain", "a", "x.rs"),
        entity("domain", "b", "tie.rs"),
        entity("domain", "a", "tie.rs"),
    ];
    let shape = change_shape(&entities, &[], &layers(), None, "scope");
    let cells = &shape.groups.layers[0].cells;
    let of = |id: &str| cells.iter().find(|c| c.id == id).expect("cell");
    assert_eq!(of("domain:b").files[0].path, "x.rs");
    assert_eq!(
        of("domain:b").files[0].entities,
        3,
        "all the file's entities"
    );
    assert_eq!(of("domain:a").files[0].path, "tie.rs");
    assert_eq!(shape.groups.counts.files, 2);
    assert_eq!(shape.groups.counts.entities, 5);
    assert_eq!(of("domain:a").counts.entities, 2);
    assert!(shape.groups.progress.is_none(), "no review, no progress");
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
    let shape = change_shape(&entities, &[], &layers(), Some(&state), "scope").groups;
    let ids: Vec<_> = shape.layers.iter().map(|l| l.id.as_str()).collect();
    assert_eq!(ids, ["domain", "application", "unplaced"], "unplaced last");
    let top = shape.progress.expect("progress");
    assert_eq!((top.files.total, top.entities.total), (4, 5));
    assert_eq!((top.entities.viewed, top.entities.unviewed), (2, 1));
    let domain = &shape.layers[0];
    let p = domain.progress.expect("layer progress");
    assert_eq!((p.files.viewed, p.files.changed, p.files.total), (1, 1, 2));
    // Cells: most unviewed first, then id.
    assert_eq!(domain.cells[0].id, "domain:a");
    for cell in &domain.cells {
        let p = cell.progress.expect("cell progress");
        assert_eq!(p.files.total, cell.counts.files);
        assert_eq!(p.entities.total, cell.counts.entities);
    }
}

#[test]
fn delete_only_files_have_their_own_capped_list() {
    let deleted: Vec<String> = (0..250).map(|i| format!("old/{i:03}.rs")).collect();
    let shape = change_shape(&[], &deleted, &layers(), None, "scope");
    assert!(shape.groups.layers.is_empty());
    assert_eq!((shape.deleted_shown, shape.deleted_total), (200, 250));
    let json = serde_json::to_value(&shape).expect("json");
    assert_eq!(json["view"], "groups");
    assert_eq!(json["deletedTotal"], 250);
}

/// Budget (docs/quality/performance.md): 1,000 changed files over 700 cells stay inside the caps of
/// ADR-0066 and the answer is small and quick.
#[test]
fn a_thousand_changed_files_stay_within_the_caps_and_budget() {
    let mut entities = Vec::new();
    for file in 0..1000 {
        let layer = ["domain", "application"][file % 2];
        let cell = format!("cell{:03}", file % 700);
        for _ in 0..3 {
            entities.push(entity(layer, &cell, &format!("f/{file}.rs")));
        }
    }
    let started = std::time::Instant::now();
    let shape = change_shape(&entities, &[], &layers(), None, "scope");
    let elapsed = started.elapsed();
    let g = &shape.groups;
    let cells: usize = g.layers.iter().map(|l| l.cells.len()).sum();
    assert!(cells <= GROUP_CELLS, "{cells}");
    assert_eq!(g.counts.files, 1000, "totals count what is cut");
    assert_eq!(g.counts.entities, 3000);
    let total: u32 = g.layers.iter().map(|l| l.cells_total).sum();
    assert!(
        total as usize > cells,
        "the cut is counted: {cells} of {total}"
    );
    assert!(
        g.layers
            .iter()
            .all(|l| l.cells_shown as usize == l.cells.len())
    );
    let bytes = serde_json::to_vec(&shape).expect("json").len();
    assert!(bytes < 256 * 1024, "{bytes} bytes");
    assert!(elapsed.as_millis() < 100, "{elapsed:?}");
}
