//! The wire fixture, from both sides: the kernel builds the requests it holds, and the Python
//! reference plugins answer them as it holds.

use std::{
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Command, Stdio},
};

use serde_json::Value;

use super::{contract, manifest, script, spec_of};
use crate::process_plugin::message::{hello, request};

const SNAPSHOT: &str = "../../fixtures/contracts/process-plugin-model.json";

/// Runs a reference plugin, sends it `requests` one per line and returns its answers.
fn converse(script_name: &str, requests: &[Value]) -> Vec<Value> {
    let mut child = Command::new("python3")
        .args(["-I", &script(script_name)])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("python3");
    let mut stdin = child.stdin.take().expect("stdin");
    let mut stdout = BufReader::new(child.stdout.take().expect("stdout"));
    let mut answers = Vec::new();
    for request in requests {
        writeln!(stdin, "{request}").expect("write");
        let mut line = String::new();
        stdout.read_line(&mut line).expect("read");
        answers.push(serde_json::from_str(&line).expect("answer is JSON"));
    }
    drop(stdin);
    child.wait().expect("exit");
    answers
}

/// The fixture with `$SNAPSHOT` and `$ROOT` filled in.
fn filled(value: &Value) -> Value {
    let snapshot = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(SNAPSHOT)
        .to_string_lossy()
        .into_owned();
    let text = value
        .to_string()
        .replace("$SNAPSHOT", &snapshot.replace('\\', "\\\\"))
        .replace("$ROOT", "/work/repo");
    serde_json::from_str(&text).expect("filled fixture")
}

#[test]
fn the_kernel_builds_the_handshake_the_fixture_shows() {
    let fixture = contract();
    for (kind, id, script_name) in [
        ("analysis", "refstats", "ref_analysis.py"),
        ("forge", "refforge", "ref_forge.py"),
    ] {
        let spec = spec_of(&manifest(
            id,
            kind,
            script_name,
            &[],
            serde_json::json!({}),
            &[],
        ));
        assert_eq!(
            request(1, "initialize", hello(&spec.id, spec.kind)),
            fixture["handshake"][kind]["request"],
            "{kind}"
        );
    }
    assert_eq!(fixture["protocolVersion"], 1);
}

#[test]
fn the_analysis_reference_plugin_answers_the_fixture() {
    let fixture = contract();
    let exchanges = [
        &fixture["handshake"]["analysis"],
        &fixture["analysis"]["results"],
        &fixture["analysis"]["run"],
    ];
    let requests: Vec<Value> = exchanges.iter().map(|x| filled(&x["request"])).collect();
    let answers = converse("ref_analysis.py", &requests);
    for (answer, exchange) in answers.iter().zip(exchanges) {
        assert_eq!(answer, &filled(&exchange["response"]));
    }
}

#[test]
fn the_forge_reference_plugin_answers_the_fixture() {
    let fixture = contract();
    let exchanges = [
        &fixture["handshake"]["forge"],
        &fixture["forge"]["listReviews"],
        &fixture["forge"]["createReview"],
        &fixture["forge"]["notOffered"],
    ];
    let requests: Vec<Value> = exchanges.iter().map(|x| x["request"].clone()).collect();
    let answers = converse("ref_forge.py", &requests);
    for (answer, exchange) in answers.iter().zip(exchanges) {
        assert_eq!(answer, &exchange["response"]);
    }
}
