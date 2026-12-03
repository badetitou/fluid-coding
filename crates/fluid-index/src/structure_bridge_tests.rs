#![cfg(unix)]

use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf, time::Instant};

use super::{StructureBridge, StructureVersion};
use crate::structure_process::TempDir;

struct Fixture {
    _root: TempDir,
    binary: PathBuf,
    worktree: PathBuf,
}

fn fixture(script: &str) -> Fixture {
    let root = TempDir::new().expect("temp dir");
    let bin = root.path.join("bin");
    let worktree = root.path.join("worktree");
    fs::create_dir_all(&bin).expect("bin dir");
    fs::create_dir_all(&worktree).expect("worktree");
    fs::write(worktree.join("marker"), "reviewed worktree\n").expect("marker");
    let binary = bin.join("structure");
    fs::write(&binary, script).expect("script");
    fs::set_permissions(&binary, fs::Permissions::from_mode(0o755)).expect("chmod");
    Fixture {
        _root: root,
        binary,
        worktree,
    }
}

const SUCCESS: &str = r#"#!/bin/sh
if [ "$1" = "--version" ]; then
  printf 'structure 0.3.5\n'
  exit 0
fi
if [ "$1" = "analyze" ]; then
  [ -f marker ] || { printf 'wrong working directory\n' >&2; exit 9; }
  out=
  while [ "$#" -gt 0 ]; do
    if [ "$1" = "-o" ]; then shift; out=$1; fi
    shift
  done
  [ -n "$out" ] || { printf 'missing -o\n' >&2; exit 9; }
  cat > "$out" <<'JSON'
{"project":"sample","language":"java",
 "layers":[{"id":"business","label":"Business","order":1}],
 "domains":["account"],
 "cells":[{"id":"business:account","layer":"business","domain":"account","size":2}],
 "edges":[{"from":0,"targets":[[0,3]]}],
 "stats":{"files":1,"symbols":2,"edges":3,"elapsed_ms":4}}
JSON
  exit 0
fi
printf 'unexpected arguments: %s\n' "$*" >&2
exit 2
"#;

#[test]
fn analyzes_the_worktree_and_reads_the_matrix() {
    let fixture = fixture(SUCCESS);
    let bridge = StructureBridge::from_binary(fixture.binary.clone()).expect("bridge");
    assert_eq!(bridge.version(), StructureVersion::new(0, 3, 5));
    let matrix = bridge.analyze(&fixture.worktree).expect("matrix");
    assert_eq!(matrix.project, "sample");
    assert_eq!(matrix.language, "java");
    assert_eq!(matrix.cells[0].id, "business:account");
    assert_eq!(matrix.edges[0].targets, vec![(0, 3)]);
}

#[test]
fn refuses_a_version_older_than_the_pinned_minimum() {
    let fixture = fixture(
        r#"#!/bin/sh
if [ "$1" = "--version" ]; then printf 'structure 0.3.4\n'; exit 0; fi
printf 'analyze must not run\n' >&2
exit 9
"#,
    );
    let error = StructureBridge::from_binary(fixture.binary.clone()).expect_err("old version");
    assert_eq!(error.code(), "structure_unsupported_version");
    assert!(error.to_string().contains("0.3.4"));
    assert!(error.to_string().contains("0.3.5"));
}

#[test]
fn reports_a_missing_binary_with_the_install_command() {
    let error =
        StructureBridge::from_binary("/definitely/not/a/structure").expect_err("missing binary");
    assert_eq!(error.code(), "structure_not_installed");
    assert!(error.to_string().contains("cargo install"));
}

#[test]
fn reports_broken_json_as_a_typed_error() {
    let fixture = fixture(
        r#"#!/bin/sh
if [ "$1" = "--version" ]; then printf 'structure 0.3.5\n'; exit 0; fi
out=
while [ "$#" -gt 0 ]; do
  if [ "$1" = "-o" ]; then shift; out=$1; fi
  shift
done
printf '{"project":' > "$out"
exit 0
"#,
    );
    let bridge = StructureBridge::from_binary(fixture.binary.clone()).expect("bridge");
    let error = bridge.analyze(&fixture.worktree).expect_err("broken json");
    assert_eq!(error.code(), "structure_invalid_matrix");
    assert!(error.to_string().contains("invalid matrix"));
}

#[test]
fn reports_a_non_zero_exit_with_truncated_stderr() {
    let fixture = fixture(
        r#"#!/bin/sh
if [ "$1" = "--version" ]; then printf 'structure 0.3.5\n'; exit 0; fi
printf 'indexer exploded\n' >&2
i=0
while [ "$i" -lt 2500 ]; do printf x >&2; i=$((i + 1)); done
exit 7
"#,
    );
    let bridge = StructureBridge::from_binary(fixture.binary.clone()).expect("bridge");
    let error = bridge
        .analyze(&fixture.worktree)
        .expect_err("failed analyze");
    assert_eq!(error.code(), "structure_analyze_failed");
    let message = error.to_string();
    assert!(message.contains("exit 7"));
    assert!(message.contains("indexer exploded"));
    assert!(message.contains('…'), "stderr is truncated");
    assert!(message.chars().count() < 2_100, "stderr stays bounded");
}

#[test]
fn kills_an_analysis_that_exceeds_the_timeout() {
    let fixture = fixture(
        r#"#!/bin/sh
if [ "$1" = "--version" ]; then printf 'structure 0.3.5\n'; exit 0; fi
exec sleep 10
"#,
    );
    let bridge = StructureBridge::from_binary(fixture.binary.clone())
        .expect("bridge")
        .with_timeout(std::time::Duration::from_millis(100));
    let started = Instant::now();
    let error = bridge.analyze(&fixture.worktree).expect_err("timeout");
    assert_eq!(error.code(), "structure_timeout");
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
}

#[test]
fn parses_the_version_line_forms() {
    for (line, expected) in [
        ("structure 0.3.5\n", (0, 3, 5)),
        ("structure-cli 0.3.6\n", (0, 3, 6)),
        ("v1.2.3", (1, 2, 3)),
        ("version 0.4.0-rc.1\n", (0, 4, 0)),
    ] {
        assert_eq!(
            super::parse_version(line),
            Some(StructureVersion::new(expected.0, expected.1, expected.2)),
            "{line:?}"
        );
    }
    assert_eq!(super::parse_version("structure unknown\n"), None);
}

fn git(dir: &std::path::Path, args: &[&str]) {
    let status = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=fixture@example.invalid",
        ])
        .args(args)
        .status()
        .expect("git runs");
    assert!(status.success(), "git {args:?} failed");
}

#[test]
fn a_clean_checkout_is_keyed_by_its_commit_and_a_dirty_one_is_not() {
    let fixture = fixture(SUCCESS);
    git(&fixture.worktree, &["init", "--quiet"]);
    git(&fixture.worktree, &["add", "marker"]);
    git(&fixture.worktree, &["commit", "--quiet", "-m", "first"]);
    let head = crate::clean_head_commit(&fixture.worktree).expect("clean head");
    assert_eq!(head.len(), 40, "a full commit id: {head}");

    fs::write(fixture.worktree.join("marker"), "edited\n").expect("edit");
    assert_eq!(crate::clean_head_commit(&fixture.worktree), None);
}
