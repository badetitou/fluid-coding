//! Linked tests on a small real TypeScript repository: one tested and one untested function.

use std::{fs, path::PathBuf, process::Command};

use fluid_core::{AnalysisState, ReviewState, ReviewStateFile, ReviewStatus, ReviewTotals};
use serde_json::Value;

use model_factory::core::{
    EntityId, EntityKind, Model, ModelBuilder, Provenance, Range, RelationKind,
};

use crate::{ModelIndex, is_test_path, linked_tests_report};

fn git(root: &PathBuf, args: &[&str]) {
    let ok = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(args)
        .status()
        .expect("git")
        .success();
    assert!(ok, "git {args:?}");
}

fn repository(name: &str, with_test: bool) -> PathBuf {
    let root = std::env::temp_dir().join(format!("fluid-linked-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("src")).expect("dirs");
    fs::write(
        root.join("src/price.ts"),
        "export function tested(): number {\n  return 1;\n}\nexport function untested(): number {\n  return 2;\n}\n",
    )
    .expect("source");
    if with_test {
        fs::write(
            root.join("src/price.spec.ts"),
            "import { tested } from './price';\nexport function checksPrice(): number {\n  return tested();\n}\n",
        )
        .expect("test");
    }
    git(&root, &["init", "-q"]);
    git(&root, &["add", "."]);
    git(&root, &["commit", "-qm", "init"]);
    root
}

fn key_of(index: &ModelIndex, name: &str) -> String {
    index
        .model()
        .entities()
        .find(|entity| entity.name() == name && entity.file() == Some("src/price.ts"))
        .map(|entity| entity.key().to_string())
        .expect(name)
}

fn rows(data: &Value) -> Vec<Vec<Value>> {
    data["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .map(|row| row.as_array().expect("row").clone())
        .collect()
}

fn review(status: ReviewStatus) -> ReviewState {
    ReviewState {
        revision: 3,
        totals: ReviewTotals::default(),
        files: vec![ReviewStateFile {
            path: "src/price.ts".into(),
            status,
        }],
    }
}

#[test]
fn a_tested_and_an_untested_function_read_found_and_none_linked_unknown() {
    let root = repository("both", true);
    let index = ModelIndex::build(&root).expect("model");
    let changed = vec![key_of(&index, "tested"), key_of(&index, "untested")];
    let result = linked_tests_report(index.model(), &changed, None);
    assert_eq!(result.state, AnalysisState::Ready);
    let table = rows(&result.data);
    let find = |name: &str| table.iter().find(|row| row[0] == name).expect(name).clone();
    assert_eq!(find("tested")[1], "linked tests found");
    assert!(
        find("tested")[3]
            .as_str()
            .expect("test")
            .contains("checksPrice")
    );
    assert_eq!(find("tested")[4], 1);
    assert_eq!(find("untested")[1], "none linked: unknown");
    assert_eq!(find("untested")[3], Value::Null);
    assert_eq!(result.data["view"], "table");
    assert_eq!(result.data["approximate"], true);
    assert_eq!(result.data["shown"], 2);
    assert_eq!(result.data["total"], 2);
    assert!(
        result.data["testRule"]
            .as_str()
            .expect("rule")
            .contains("spec")
    );
    assert_eq!(result.data["unviewedNoneLinked"], Value::Null, "no review");
}

#[test]
fn unviewed_code_with_no_link_comes_first_and_viewed_is_last() {
    let root = repository("order", true);
    let index = ModelIndex::build(&root).expect("model");
    let changed = vec![key_of(&index, "tested"), key_of(&index, "untested")];
    let unviewed = review(ReviewStatus::Unviewed);
    let result = linked_tests_report(index.model(), &changed, Some(&unviewed));
    let table = rows(&result.data);
    assert_eq!(table[0][0], "untested");
    assert_eq!(table[0][2], "unviewed");
    assert_eq!(result.data["unviewedNoneLinked"], 1);
    let viewed = review(ReviewStatus::Viewed);
    let result = linked_tests_report(index.model(), &changed, Some(&viewed));
    assert_eq!(rows(&result.data)[0][2], "viewed");
    assert_eq!(result.data["unviewedNoneLinked"], 0);
}

#[test]
fn a_model_with_no_recognised_test_code_is_unsupported_not_empty() {
    let root = repository("none", false);
    let index = ModelIndex::build(&root).expect("model");
    let changed = vec![key_of(&index, "untested")];
    let result = linked_tests_report(index.model(), &changed, None);
    assert_eq!(result.state, AnalysisState::Unsupported);
    assert_eq!(result.data["code"], "no_test_code");
}

#[test]
fn the_path_rule_recognises_the_usual_test_files() {
    for path in [
        "crates/x/src/foo_tests.rs",
        "app/FooIT.java",
        "app/FooITCase.java",
        "app/FooTestCase.java",
        "app/FooSpec.scala",
        "lib/testing/helpers.ts",
        "src/test/java/a/FooTest.java",
        "web/a.spec.ts",
        "web/a.test.tsx",
        "pkg/tests/x.py",
        "pkg/test_x.py",
        "pkg/x_test.go",
        "Moose-Tests/MooseModelTest.class.st",
        "src/__tests__/a.ts",
    ] {
        assert!(is_test_path(path), "{path}");
    }
    for path in [
        "src/price.ts",
        "src/Latest.java",
        "src/contest/a.rs",
        "Test.java",
        "spring-boot-test/src/main/java/a/Support.java",
        "spring-boot-test/src/main/java/a/test/Support.java",
        "src/EDIT.java",
        "IT.java",
        "Spec.rb",
    ] {
        assert!(!is_test_path(path), "{path}");
    }
}

/// A hand-built Model: entities in files, calls with a chosen provenance.
struct Built(ModelBuilder);

impl Built {
    fn new() -> Self {
        Self(ModelBuilder::new())
    }

    fn function(&mut self, name: &str, file: &str) -> EntityId {
        let id = self.0.entity(name, EntityKind::Function, name);
        self.0.set_source(id, file, Range::new(0, 0, 3, 0), None);
        id
    }

    fn calls(&mut self, from: EntityId, to: EntityId, provenance: Provenance) {
        self.0.relate(&RelationKind::Calls, from, to, provenance);
    }

    fn model(self) -> Model {
        self.0.build()
    }
}

fn cell(result: &fluid_core::PluginResult, name: &str, column: usize) -> Value {
    rows(&result.data)
        .into_iter()
        .find(|row| row[0] == name)
        .expect(name)[column]
        .clone()
}

fn keys(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

#[test]
fn a_link_through_two_calls_is_two_hops_and_resolved() {
    let mut built = Built::new();
    let test = built.function("t", "src/a.spec.ts");
    let (a, b) = (
        built.function("a", "src/a.ts"),
        built.function("b", "src/b.ts"),
    );
    built.calls(test, a, Provenance::Frontend);
    built.calls(a, b, Provenance::Frontend);
    let result = linked_tests_report(&built.model(), &keys(&["b"]), None);
    assert_eq!(cell(&result, "b", 1), "linked tests found");
    assert_eq!(cell(&result, "b", 4), 2);
    assert_eq!(cell(&result, "b", 5), "resolved");
}

#[test]
fn a_syntax_only_edge_makes_the_whole_path_approximate() {
    let mut built = Built::new();
    let test = built.function("t", "src/a.spec.ts");
    let (a, b) = (
        built.function("a", "src/a.ts"),
        built.function("b", "src/b.ts"),
    );
    built.calls(test, a, Provenance::TreeSitter);
    built.calls(a, b, Provenance::Frontend);
    let result = linked_tests_report(&built.model(), &keys(&["a", "b"]), None);
    assert_eq!(cell(&result, "a", 5), "approximate");
    assert_eq!(cell(&result, "b", 5), "approximate");
}

#[test]
fn a_resolved_path_of_the_same_length_replaces_an_approximate_one() {
    let mut built = Built::new();
    let first = built.function("a_t", "src/a.spec.ts");
    let second = built.function("b_t", "src/b.spec.ts");
    let target = built.function("x", "src/x.ts");
    built.calls(first, target, Provenance::TreeSitter);
    built.calls(second, target, Provenance::Frontend);
    let result = linked_tests_report(&built.model(), &keys(&["x"]), None);
    assert_eq!(cell(&result, "x", 5), "resolved");
    assert!(
        cell(&result, "x", 3)
            .as_str()
            .expect("test")
            .starts_with("b_t")
    );
}

#[test]
fn more_rows_than_the_cap_say_n_of_m() {
    let mut built = Built::new();
    built.function("t", "src/a.spec.ts");
    let names: Vec<String> = (0..600).map(|i| format!("f{i:03}")).collect();
    for name in &names {
        built.function(name, "src/a.ts");
    }
    let result = linked_tests_report(&built.model(), &names, None);
    assert_eq!(result.data["shown"], crate::MAX_LINKED_ROWS);
    assert_eq!(result.data["total"], 600);
    assert_eq!(rows(&result.data).len(), crate::MAX_LINKED_ROWS);
}

#[test]
fn changed_and_skimmed_files_rank_between_unviewed_and_viewed() {
    let mut built = Built::new();
    let test = built.function("t", "src/a.spec.ts");
    for (name, file) in [("lone_changed", "src/c.ts"), ("lone_skimmed", "src/s.ts")] {
        built.function(name, file);
    }
    let linked = built.function("linked_unviewed", "src/u.ts");
    let seen = built.function("linked_viewed", "src/v.ts");
    built.calls(test, linked, Provenance::Frontend);
    built.calls(test, seen, Provenance::Frontend);
    let file = |path: &str, status| ReviewStateFile {
        path: path.into(),
        status,
    };
    let state = ReviewState {
        revision: 1,
        totals: ReviewTotals::default(),
        files: vec![
            file("src/c.ts", ReviewStatus::Changed),
            file("src/s.ts", ReviewStatus::Skimmed),
            file("src/u.ts", ReviewStatus::Unviewed),
            file("src/v.ts", ReviewStatus::Viewed),
        ],
    };
    let all = keys(&[
        "linked_viewed",
        "linked_unviewed",
        "lone_skimmed",
        "lone_changed",
    ]);
    let result = linked_tests_report(&built.model(), &all, Some(&state));
    let order: Vec<Value> = rows(&result.data)
        .into_iter()
        .map(|r| r[0].clone())
        .collect();
    assert_eq!(
        order,
        [
            "lone_changed",
            "lone_skimmed",
            "linked_unviewed",
            "linked_viewed"
        ]
    );
    assert_eq!(cell(&result, "lone_changed", 2), "changed since viewed");
    assert_eq!(result.data["unviewedNoneLinked"], 1);
}

#[test]
fn containers_tests_and_unknown_keys_are_counted_as_skipped() {
    let mut built = Built::new();
    let test = built.function("t", "src/a.spec.ts");
    let class = built.0.entity("Cls", EntityKind::Class, "Cls");
    built
        .0
        .set_source(class, "src/c.ts", Range::new(0, 0, 9, 0), None);
    let method = built.function("m", "src/c.ts");
    built.0.set_parent(method, Some(class));
    built.calls(test, method, Provenance::Frontend);
    let all = keys(&["Cls", "m", "t", "gone"]);
    let result = linked_tests_report(&built.model(), &all, None);
    assert_eq!(result.data["total"], 1);
    assert_eq!(result.data["skipped"], 3);
    assert_eq!(result.data["skippedContainers"], 1);
    assert_eq!(result.data["skippedTestCode"], 1);
    assert_eq!(result.data["skippedNotInModel"], 1);
}
