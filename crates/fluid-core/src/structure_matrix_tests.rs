use std::collections::BTreeMap;

use super::*;

const FIXTURE: &str = include_str!("../../../fixtures/contracts/structure-matrix.json");
const EXAMPLE: &str = include_str!("../../../docs/contracts/structure-matrix.example.json");

fn parsed() -> StructureMatrix {
    serde_json::from_str(FIXTURE).expect("shared structure matrix fixture")
}

#[test]
fn shared_fixture_round_trips_and_validates() {
    let matrix = parsed();
    matrix.validate().expect("valid matrix");
    let expected: serde_json::Value = serde_json::from_str(FIXTURE).expect("fixture json");
    let actual = serde_json::to_value(&matrix).expect("serialized matrix");
    assert_eq!(actual, expected);
}

#[test]
fn docs_example_is_the_shared_fixture() {
    let example: serde_json::Value = serde_json::from_str(EXAMPLE).expect("docs example");
    let fixture: serde_json::Value = serde_json::from_str(FIXTURE).expect("shared fixture");
    assert_eq!(example, fixture);
}

#[test]
fn cells_sum_to_the_source_file_total_and_order_is_stable() {
    let matrix = parsed();

    // The fixture has one top-level symbol per source file and every cell attributes its file.
    // `stats.symbols` still counts members, which is not what a cell's `symbols` counts.
    assert_eq!(matrix.classified_files(), Some(matrix.stats.files));
    assert_eq!(matrix.classified_symbols(), matrix.stats.files);
    assert!(matrix.stats.symbols > matrix.classified_symbols());

    let layers: Vec<(u32, &str)> = matrix
        .layers
        .iter()
        .map(|layer| (layer.order, layer.id.as_str()))
        .collect();
    assert!(layers.windows(2).all(|pair| pair[0] <= pair[1]));
    assert!(matrix.domains.windows(2).all(|pair| pair[0] < pair[1]));

    let layer_orders: BTreeMap<&str, u32> = matrix
        .layers
        .iter()
        .map(|layer| (layer.id.as_str(), layer.order))
        .collect();
    let cells: Vec<(u32, &str, &str)> = matrix
        .cells
        .iter()
        .map(|cell| {
            (
                *layer_orders.get(cell.layer.as_str()).expect("known layer"),
                cell.layer.as_str(),
                cell.domain.as_str(),
            )
        })
        .collect();
    assert!(cells.windows(2).all(|pair| pair[0] <= pair[1]));
    assert!(matrix.cells.iter().all(|cell| cell.symbols > 0));
}

#[test]
fn reads_the_raw_structure_size_field_without_inventing_file_counts() {
    let raw: StructureMatrix = serde_json::from_str(
        r#"{
            "project": "sample",
            "language": "java",
            "layers": [{ "id": "business", "label": "Business", "order": 1 }],
            "domains": ["account"],
            "cells": [{
                "id": "business:account",
                "layer": "business",
                "domain": "account",
                "size": 2
            }],
            "edges": [],
            "stats": { "files": 1, "symbols": 2, "edges": 0, "elapsed_ms": 4 }
        }"#,
    )
    .expect("raw structure matrix");

    assert_eq!(raw.cells[0].symbols, 2);
    assert_eq!(raw.cells[0].files, None);
    assert_eq!(raw.classified_files(), None);
    raw.validate().expect("raw matrix without file counts");
}

#[test]
fn empty_cells_are_rejected() {
    let mut matrix = parsed();
    matrix.cells[0].symbols = 0;
    assert!(matrix.validate().unwrap_err().contains("empty"));
}

#[test]
fn unknown_nested_fields_are_rejected_but_the_top_level_stays_additive() {
    let mut value: serde_json::Value = serde_json::from_str(FIXTURE).expect("fixture json");
    value["future_summary"] = true.into();
    serde_json::from_value::<StructureMatrix>(value).expect("top-level additive field");

    let mut value: serde_json::Value = serde_json::from_str(FIXTURE).expect("fixture json");
    value["cells"][0]["future_size"] = 3.into();
    assert!(
        serde_json::from_value::<StructureMatrix>(value).is_err(),
        "nested contract objects are closed"
    );
}

#[test]
fn rejects_broken_cross_references_and_unstable_order() {
    let mut matrix = parsed();
    matrix.cells[0].layer = "missing".into();
    assert!(matrix.validate().unwrap_err().contains("unknown layer"));

    let mut matrix = parsed();
    matrix.cells[0].id = "wrong".into();
    assert!(matrix.validate().unwrap_err().contains("does not match"));

    let mut matrix = parsed();
    matrix.edges[0].targets = vec![(99, 1)];
    assert!(matrix.validate().unwrap_err().contains("outside"));

    let mut matrix = parsed();
    matrix.domains.swap(0, 1);
    assert!(matrix.validate().unwrap_err().contains("out of order"));

    let mut matrix = parsed();
    matrix.cells.swap(0, 1);
    assert!(matrix.validate().unwrap_err().contains("out of order"));

    let mut matrix = parsed();
    matrix.layers[0].id = "zzz".into();
    matrix.layers[1].order = 0;
    assert!(
        matrix
            .validate()
            .unwrap_err()
            .contains("layer `business` is out of order")
    );

    let mut matrix = parsed();
    matrix.domains.push("unused".into());
    assert!(matrix.validate().unwrap_err().contains("has no cell"));

    let mut matrix = parsed();
    matrix.cells[0].files = Some(2);
    assert!(matrix.validate().unwrap_err().contains("stats.files"));

    let mut matrix = parsed();
    matrix.edges[0].targets.push((1, 0));
    assert!(matrix.validate().unwrap_err().contains("zero weight"));
}
