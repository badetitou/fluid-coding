//! Tests for the review findings: hostile costs, model precedence, ids, kinds, invariant failures.

use serde_json::{Value, json};

use super::super::model::{SessionTrace, TraceSpan};
use super::invariants;
use super::tests::{attr, map, session, span, tokens, trace, usd};

fn call(id: &str, parent: Option<&str>, start: i64) -> TraceSpan {
    span(id, parent, "execute_tool", start, 100)
}

fn chat(id: &str, parent: &str, start: i64) -> TraceSpan {
    let mut chat = span(id, Some(parent), "chat", start, 10);
    chat.tokens = tokens(1, 1, 0, 0);
    chat
}

#[test]
fn hostile_costs_stay_finite_numbers_and_never_shrink() {
    let max = 9_007_199_254.740_991;
    let mut huge = chat("a", "run", 100);
    huge.cost = usd(1e305);
    let mut big = chat("b", "run", 200);
    big.cost = usd(f64::MAX);
    let mut nan = chat("n", "run", 250);
    nan.cost = usd(f64::NAN);
    let mut fine = chat("c", "run", 300);
    fine.cost = usd(0.5);
    let data = trace(vec![
        span("run", None, "invoke_agent", 0, 1_000),
        huge,
        big,
        nan,
        fine,
        call("t", Some("a"), 400),
    ]);
    let out = map(&data);
    assert_eq!(out.prompts[0].c, max, "an overflow clamps, it is not 0");
    assert_eq!(out.sessions[0].cost, max);
    let json = serde_json::to_value(&out).expect("json");
    assert!(json["prompts"][0]["c"].is_number());
    assert_eq!(json["requests"][0][7], json!(max));
    assert_eq!(json["requests"][2][7], json!(0.0), "a NaN cost counts as 0");
}

#[test]
fn a_sum_never_maps_below_one_of_its_spans() {
    let mut a = chat("a", "run", 100);
    a.cost = usd(1e302);
    let mut b = chat("b", "run", 200);
    b.cost = usd(1e302);
    let out = map(&trace(vec![
        span("run", None, "invoke_agent", 0, 1_000),
        a,
        b,
        call("t", Some("a"), 400),
    ]));
    let single = serde_json::to_value(&out).expect("json")["requests"][0][7]
        .as_f64()
        .expect("cost");
    assert!(out.prompts[0].c >= single && out.prompts[0].c > 0.0);
    assert!(out.sessions[0].cost >= single);
}

#[test]
fn token_figures_stay_within_what_javascript_reads() {
    let safe: u64 = 9_007_199_254_740_991;
    let mut a = chat("a", "run", 100);
    a.tokens = tokens(u64::MAX, u64::MAX, 0, 0);
    let mut b = chat("b", "run", 200);
    b.tokens = tokens(u64::MAX, u64::MAX, 0, 0);
    let out = map(&trace(vec![
        span("run", None, "invoke_agent", 0, 1_000),
        a,
        b,
        call("t", Some("a"), 400),
    ]));
    assert_eq!(out.prompts[0].tk[0], safe);
    assert_eq!(out.prompts[0].tk[1], safe);
    let json = serde_json::to_value(&out).expect("json");
    assert_eq!(json["requests"][0][3], json!(safe));
    assert_eq!(json["requests"][0][4], json!(safe));
}

#[test]
fn a_response_model_wins_over_a_more_used_request_model() {
    let mut x = chat("a", "run", 100);
    x.response_model = Some("model-x".into());
    let mut y = chat("b", "run", 200);
    y.request_model = Some("model-y".into());
    let mut z = chat("c", "run", 300);
    z.request_model = Some("model-y".into());
    let out = map(&trace(vec![
        span("run", None, "invoke_agent", 0, 1_000),
        x,
        y,
        z,
        call("t", Some("a"), 400),
    ]));
    assert_eq!(out.prompts[0].m, "model-x");
}

#[test]
fn request_models_count_when_no_response_model_is_set() {
    let mut y = chat("b", "run", 200);
    y.request_model = Some("model-y".into());
    let out = map(&trace(vec![
        span("run", None, "invoke_agent", 0, 1_000),
        y,
        call("t", Some("b"), 400),
    ]));
    assert_eq!(out.prompts[0].m, "model-y");
}

#[test]
fn a_tie_between_models_takes_the_first_by_name() {
    let mut b = chat("a", "run", 100);
    b.response_model = Some("m-b".into());
    let mut a = chat("b", "run", 200);
    a.response_model = Some("m-a".into());
    let out = map(&trace(vec![
        span("run", None, "invoke_agent", 0, 1_000),
        b,
        a,
        call("t", Some("a"), 400),
    ]));
    assert_eq!(out.prompts[0].m, "m-a");
}

#[test]
fn tool_names_strip_only_underscore_dash_and_space() {
    let named = |name: &str| {
        let mut tool = call(name, None, 0);
        tool.tool_name = Some(name.into());
        tool
    };
    let spans = vec![
        named("Read.file"),
        named("web.fetch"),
        named("Web Fetch"),
        named("read-file"),
        named("Read_File"),
    ];
    let out = map(&trace(spans));
    let kinds: Vec<i64> = out.calls.chunks(8).map(|c| c[2]).collect();
    assert_eq!(kinds, vec![4, 4, 3, 1, 1]);
}

#[test]
fn agent_ids_are_sanitised_capped_and_given_a_fallback() {
    let long = "x".repeat(300);
    let mut spans = vec![span("root", None, "invoke_agent", 0, 10_000)];
    for (n, id) in ["a/b:c", "///", long.as_str()].into_iter().enumerate() {
        spans.push(span(
            id,
            Some("root"),
            "invoke_agent",
            10 + i64::try_from(n).unwrap_or(0),
            100,
        ));
    }
    spans.push(call("t", Some("root"), 500));
    let out = map(&trace(spans));
    let ids: Vec<&str> = out.agents.iter().map(|a| a.2.as_str()).collect();
    assert_eq!(ids.len(), 3);
    assert_eq!(ids[0], "abc");
    assert_eq!(ids[1], "agent-1");
    assert_eq!(ids[2], "x".repeat(200));
}

#[test]
fn whole_session_ids_that_collide_get_a_suffix() {
    let mut data = SessionTrace {
        sessions: vec![session("a/b", "c1"), session("a:b", "c2")],
        spans: vec![],
    };
    for (n, conversation) in ["c1", "c2"].iter().enumerate() {
        let mut extra = call(&format!("e{n}"), None, 0);
        extra.session_id = Some((*conversation).into());
        extra.conversation_id = Some((*conversation).into());
        data.spans.push(extra);
    }
    let out = map(&data);
    assert_eq!(out.sessions[0].uid, "ab");
    assert_ne!(out.sessions[0].uid, out.sessions[1].uid);
    assert!(
        out.sessions[1]
            .uid
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    );
}

fn valid() -> Value {
    let mut tool = call("t", None, 0);
    attr(&mut tool, "k", "v");
    let out = map(&trace(vec![tool, call("u", None, 2_000)]));
    serde_json::to_value(&out).expect("json")
}

#[test]
fn the_invariant_checker_rejects_broken_datasets() {
    assert!(invariants::check(&valid()).is_ok());

    let mut missing = valid();
    missing.as_object_mut().expect("object").remove("kinds");
    assert!(invariants::check(&missing).is_err());

    let mut extra = valid();
    extra["calls"].as_array_mut().expect("calls").push(json!(0));
    assert!(invariants::check(&extra).is_err());

    let mut kind = valid();
    kind["calls"][2] = json!(99);
    assert!(invariants::check(&kind).is_err());

    let mut unordered = valid();
    unordered["calls"][0] = json!(5);
    assert!(invariants::check(&unordered).is_err());

    let mut session = valid();
    session["calls"][3] = json!(7);
    assert!(invariants::check(&session).is_err());

    let mut detail = valid();
    detail["details"][0] = json!("x");
    assert!(invariants::check(&detail).is_err());
}

#[test]
fn the_checker_rejects_broken_rows() {
    let mut data = valid();
    data["requests"] = json!([[0, 0, -1, 1, 1, 0, 0, null, 9]]);
    assert!(invariants::check(&data).is_err(), "a request row of 9");

    let mut cost = valid();
    cost["requests"] = json!([[0, 0, -1, 1, 1, 0, 0, "x"]]);
    assert!(invariants::check(&cost).is_err(), "a text cost");

    let mut agent_request = valid();
    agent_request["agentRequests"] = json!([[0, 0, -1, 1, 1, 0, 0, null]]);
    assert!(invariants::check(&agent_request).is_err());

    let mut fail = valid();
    fail["fails"] = json!([0, 0, 0, 0]);
    fail["failClasses"] = json!(["x"]);
    fail["failPats"] = json!(["x"]);
    fail["failMsgs"] = json!(["x"]);
    assert!(invariants::check(&fail).is_err(), "a fail without flag 2");

    let mut agents = valid();
    agents["agents"] = json!([[0, -1]]);
    assert!(invariants::check(&agents).is_err(), "an agent of 2 items");

    let mut tk = valid();
    tk["prompts"][0]["tk"] = json!([0, 0, 0]);
    assert!(invariants::check(&tk).is_err(), "tk of 3 figures");

    let mut ends = valid();
    ends["prompts"][0]["e"] = json!(-5);
    assert!(invariants::check(&ends).is_err(), "e before t");
}
