//! Linked tests on a small real TypeScript repository: one tested and one untested function.

use std::{fs, path::PathBuf, process::Command};

use fluid_core::{AnalysisState, ReviewState, ReviewStateFile, ReviewStatus, ReviewTotals};
use serde_json::Value;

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
    assert_eq!(find("tested")[2], "found");
    assert!(
        find("tested")[3]
            .as_str()
            .expect("test")
            .contains("checksPrice")
    );
    assert_eq!(find("tested")[4], 1);
    assert_eq!(find("untested")[2], "none linked: unknown");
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
    assert_eq!(table[0][6], "unviewed");
    assert_eq!(result.data["unviewedNoneLinked"], 1);
    let viewed = review(ReviewStatus::Viewed);
    let result = linked_tests_report(index.model(), &changed, Some(&viewed));
    assert_eq!(rows(&result.data)[0][6], "viewed");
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
    ] {
        assert!(!is_test_path(path), "{path}");
    }
}
