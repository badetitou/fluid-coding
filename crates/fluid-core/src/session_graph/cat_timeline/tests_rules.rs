//! More rule tests: sessions, ids, prompts, requests, flags, agents and failures.

use super::super::model::{SessionTrace, TraceSpan};
use super::tests::{BASE, attr, map, opts, session, span, tokens, trace, usd};
use super::{CatError, cat_dataset};

fn call(id: &str, parent: Option<&str>, start: i64) -> TraceSpan {
    span(id, parent, "execute_tool", start, 100)
}

#[test]
fn sessions_without_a_span_are_omitted_and_indexes_follow() {
    let mut data = trace(vec![]);
    data.sessions = vec![session("empty", "none"), session("busy", "conv")];
    data.spans = vec![call("c", None, 0)];
    let out = map(&data);
    assert_eq!(out.sessions.len(), 1);
    assert_eq!(out.sessions[0].id, "busy");
    assert_eq!(out.calls[3], 0);
}

#[test]
fn session_range_comes_from_its_own_spans() {
    let mut data = trace(vec![call("a", None, 4_000), call("b", None, 9_000)]);
    data.sessions[0].start_ms = 0;
    data.sessions[0].end_ms = 1;
    let out = map(&data);
    // Times count from t0, the earliest span start; the session's own start_ms/end_ms are ignored.
    assert_eq!((out.sessions[0].a, out.sessions[0].b), (0, 5));
    assert_eq!(out.t0, BASE / 1000 + 4);
}

#[test]
fn ids_are_sanitised_short_and_unique() {
    let mut data = trace(vec![call("c", None, 0)]);
    data.sessions = vec![
        session("abcdefgh-1111", "conv"),
        session("abcdefgh-2222", "other"),
        session("a/b c:d", "x"),
        session("///", "y"),
        session("", "conv-9"),
    ];
    for (n, conversation) in ["conv", "other", "x", "y", "conv-9"].iter().enumerate() {
        let mut extra = call(&format!("e{n}"), None, 0);
        extra.session_id = Some((*conversation).into());
        extra.conversation_id = Some((*conversation).into());
        data.spans.push(extra);
    }
    let out = map(&data);
    let ids: Vec<&str> = out.sessions.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids[0], "abcdefgh");
    assert_eq!(
        ids[1], "abcdefgh-1",
        "a collision extends by the session index"
    );
    assert_eq!(ids[2], "abcd");
    assert_eq!(ids[3], "3", "an empty sanitised id falls back to the index");
    assert_eq!(ids[4], "4");
    let uids: Vec<&str> = out.sessions.iter().map(|s| s.uid.as_str()).collect();
    assert_eq!(uids[0], "abcdefgh-1111");
    assert_eq!(uids[3], "y");
    assert_eq!(uids[4], "conv-9", "uid falls back to the conversation id");
    assert!(out.sessions.iter().all(|s| {
        s.id.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    }));
}

#[test]
fn host_entry_and_cost_of_a_session() {
    let mut data = trace(vec![]);
    data.sessions[0].provider = "codex".into();
    data.sessions[0].agent = "codex".into();
    let mut chat = span("a", None, "chat", 0, 10);
    chat.tokens = tokens(10, 1, 0, 0);
    chat.cost = usd(0.5);
    let mut eur = span("b", None, "chat", 5, 10);
    eur.cost = Some(crate::Cost {
        currency: "EUR".into(),
        amount: 9.0,
    });
    data.spans = vec![chat, eur, call("c", None, 20)];
    let out = map(&data);
    assert_eq!(out.sessions[0].host.as_deref(), Some("codex"));
    assert_eq!(out.sessions[0].entry, "codex");
    assert_eq!(out.sessions[0].cost, 0.5);
    let claude = map(&trace(vec![call("c", None, 0)]));
    assert_eq!(claude.sessions[0].host, None);
}

#[test]
fn input_is_clamped_at_zero_and_cache_is_split_out() {
    let mut chat = span("a", None, "chat", 0, 10);
    chat.tokens = tokens(900, 50, 4_000, 600);
    let mut plain = span("b", None, "chat", 1_000, 10);
    plain.tokens = tokens(5_000, 10, 4_000, 600);
    let out = map(&trace(vec![chat, plain, call("c", None, 2_000)]));
    assert_eq!(
        (out.requests[0].3, out.requests[0].5, out.requests[0].6),
        (0, 4_000, 600)
    );
    assert_eq!(out.requests[1].3, 400);
    assert_eq!(out.prompts[0].tk, [0, 50, 4_000, 600, 1, 0]);
}

#[test]
fn run_tokens_are_not_counted_twice() {
    let mut run = span("run", None, "invoke_agent", 0, 10_000);
    run.tokens = tokens(9_999, 999, 0, 0);
    let mut chat = span("chat", Some("run"), "chat", 100, 500);
    chat.tokens = tokens(100, 10, 0, 0);
    chat.response_model = Some("m-a".into());
    chat.cost = usd(0.25);
    let mut chat2 = span("chat2", Some("run"), "chat", 700, 500);
    chat2.tokens = tokens(50, 5, 0, 0);
    chat2.request_model = Some("m-b".into());
    chat2.response_model = Some("m-a".into());
    chat2.cost = usd(0.25);
    let out = map(&trace(vec![run, chat, chat2, call("t", Some("chat"), 800)]));
    assert_eq!(out.prompts.len(), 1);
    assert_eq!(out.prompts[0].tk, [150, 15, 0, 0, 2, 0]);
    assert_eq!(out.prompts[0].m, "m-a");
    assert_eq!(out.prompts[0].c, 0.5);
    assert_eq!(out.requests.len(), 2);
    assert_eq!(out.calls[7], 0);
}

#[test]
fn a_run_without_chat_counts_its_own_tokens_and_a_transcript_chat_root_too() {
    let mut run = span("run", None, "invoke_agent", 0, 10_000);
    run.tokens = tokens(70, 7, 0, 0);
    let mut turn = span("turn", None, "chat", 20_000, 5_000);
    turn.tokens = tokens(30, 3, 0, 0);
    let out = map(&trace(vec![run, turn, call("t", Some("turn"), 21_000)]));
    assert_eq!(out.prompts[0].tk, [70, 7, 0, 0, 0, 0]);
    assert_eq!(out.prompts[1].tk, [30, 3, 0, 0, 1, 0]);
    assert_eq!(out.prompts[1].m, "");
    assert_eq!(out.requests[0].7, None, "no cost means null");
    assert_eq!((out.requests[0].2, out.calls[7]), (1, 1));
}

#[test]
fn orphan_provider_spans_are_prompt_roots() {
    let mut chat = span("chat", Some("missing"), "chat", 0, 10);
    chat.tokens = tokens(1, 1, 0, 0);
    let out = map(&trace(vec![chat, call("tool", None, 100)]));
    assert_eq!(out.prompts.len(), 2);
}

#[test]
fn calls_keep_order_inside_one_second() {
    let out = map(&trace(vec![
        call("late", None, 900),
        call("early", None, 100),
        call("same-a", None, 500),
        call("same-b", None, 500),
    ]));
    // Order: early (100 ms), same-a, same-b (500 ms, span order), late (900 ms).
    assert_eq!(out.tools, vec!["Bash"]);
    let prompts: Vec<i64> = out.calls.chunks(8).map(|c| c[7]).collect();
    assert_eq!(prompts, vec![0, 1, 2, 3]);
    assert!(out.calls.chunks(8).all(|c| c[0] == 0));
}

#[test]
fn flags_cover_subagent_failure_and_no_end() {
    let mut failed = call("fail", Some("sub"), 3_000);
    failed.error_type = Some("tool_error".into());
    let mut open = call("open", None, 4_000);
    attr(&mut open, "fluid.source", "transcript");
    attr(&mut open, "fluid.timing", "no-end");
    let out = map(&trace(vec![
        call("main", None, 1_000),
        span("sub", Some("main"), "invoke_agent", 2_000, 5_000),
        call("inner", Some("sub"), 2_500),
        failed,
        open,
    ]));
    let flags: Vec<i64> = out.calls.chunks(8).map(|c| c[4]).collect();
    assert_eq!(flags, vec![0, 1, 3, 4]);
}

#[test]
fn subagents_are_listed_with_their_calls_and_requests() {
    let mut chat = span("chat-sub", Some("sub"), "chat", 2_100, 100);
    chat.tokens = tokens(10, 1, 0, 0);
    chat.cost = usd(0.125);
    let out = map(&trace(vec![
        span("root", None, "invoke_agent", 0, 9_000),
        span("sub", Some("root"), "invoke_agent", 2_000, 5_000),
        chat,
        call("inner", Some("sub"), 2_500),
        call("main", Some("root"), 8_000),
    ]));
    assert_eq!(out.agents.len(), 1);
    assert_eq!(
        (out.agents[0].0, out.agents[0].1, out.agents[0].2.as_str()),
        (0, -1, "sub")
    );
    assert_eq!(out.call_agents, vec![1, 0]);
    assert_eq!(out.requests.len(), 0);
    assert_eq!(out.agent_requests.len(), 1);
    assert_eq!((out.agent_requests[0].1, out.agent_requests[0].8), (0, 0));
    assert_eq!(out.agent_requests[0].7, Some(0.125));
}

#[test]
fn fails_come_from_tool_spans_only() {
    let mut chat = span("chat", None, "chat", 0, 10);
    chat.error_type = Some("run_failed".into());
    let mut run = span("run", None, "invoke_agent", 5, 10);
    run.error_type = Some("run_failed".into());
    let mut bad = call("bad", None, 1_000);
    bad.error_type = Some("tool_error".into());
    let mut worse = call("worse", None, 2_000);
    worse.error_type = Some("429".into());
    attr(&mut worse, "error.message", "rate limited");
    let mut same = call("same", None, 3_000);
    same.error_type = Some("tool_error".into());
    let out = map(&trace(vec![chat, run, bad, worse, same]));
    assert_eq!(out.fail_classes, vec!["tool_error", "429"]);
    assert_eq!(out.fail_pats, vec!["tool_error", "429"]);
    assert_eq!(out.fail_msgs, vec!["tool_error", "rate limited"]);
    assert_eq!(out.fails, vec![0, 0, 0, 0, 1, 1, 1, 1, 2, 0, 0, 0]);
    assert_eq!(out.calls.chunks(8).filter(|c| c[4] & 2 != 0).count(), 3);
}

#[test]
fn kinds_follow_the_tool_name_and_mcp_tag() {
    let named = |name: &str| {
        let mut tool = call(name, None, 0);
        tool.tool_name = Some(name.into());
        tool
    };
    let mut mcp = named("pharo_image_list");
    attr(&mut mcp, "mcp.server", "pharo");
    let spans = vec![
        named("Bash"),
        named("exec_command"),
        named("Read"),
        named("apply_patch"),
        named("Grep"),
        named("WebFetch"),
        named("web_search"),
        named("Task"),
        named("mcp__pharo__image_list"),
        mcp,
        named("Mystery"),
    ];
    let out = map(&trace(spans));
    let kinds: Vec<i64> = out.calls.chunks(8).map(|c| c[2]).collect();
    assert_eq!(kinds, vec![0, 0, 1, 1, 1, 3, 3, 2, 4, 4, 4]);
    assert_eq!(out.tools.len(), 11);
}

#[test]
fn strings_are_kept_once() {
    let out = map(&trace(vec![call("a", None, 0), call("b", None, 100)]));
    assert_eq!(out.tools, vec!["Bash"]);
    assert_eq!(out.details, vec![""]);
}

#[test]
fn spans_are_matched_to_their_session_by_conversation_or_root() {
    let mut data = SessionTrace {
        sessions: vec![session("s1", "conv-1"), session("s2", "conv-2")],
        spans: vec![],
    };
    let mut first = call("a", None, 0);
    first.session_id = Some("conv-1".into());
    first.conversation_id = Some("conv-1".into());
    let mut second = span("root", None, "chat", 100, 10);
    second.session_id = Some("conv-2".into());
    second.conversation_id = None;
    let mut inherits = call("b", Some("root"), 200);
    inherits.session_id = Some("agent-only".into());
    inherits.conversation_id = None;
    data.spans = vec![first, second, inherits];
    let out = map(&data);
    let sessions: Vec<i64> = out.calls.chunks(8).map(|c| c[3]).collect();
    assert_eq!(sessions, vec![0, 1]);
}

#[test]
fn cycles_and_self_parents_do_not_loop() {
    let mut a = span("a", Some("b"), "chat", 0, 10);
    a.tokens = tokens(1, 1, 0, 0);
    let b = span("b", Some("a"), "execute_tool", 10, 10);
    let c = span("c", Some("c"), "execute_tool", 20, 10);
    let out = map(&trace(vec![a, b, c]));
    // The a-b cycle is cut at one root (its chat tokens count once); the self-parent is its own root.
    assert_eq!(out.prompts.len(), 2);
    assert_eq!(out.calls.len(), 16, "two calls of 8");
    let prompts: Vec<i64> = out.calls.chunks(8).map(|c| c[7]).collect();
    assert_eq!(prompts, vec![0, 1]);
    assert_eq!(out.prompts[0].tk, [1, 1, 0, 0, 1, 0]);
}

#[test]
fn t0_floors_and_starts_count_from_it() {
    let data = trace(vec![
        span("a", None, "execute_tool", 500, 10),
        span("b", None, "execute_tool", 1_499, 10),
        span("c", None, "execute_tool", 1_500, 10),
    ]);
    let out = map(&data);
    assert_eq!(out.t0, BASE / 1000);
    let starts: Vec<i64> = out.calls.chunks(8).map(|c| c[0]).collect();
    // t0 floors to a whole second (BASE), so the starts count from it, not from the earliest ms.
    assert_eq!(starts, vec![0, 1, 1]);
}

#[test]
fn boundary_times_map_and_one_past_fails() {
    let limit: i64 = 2_147_483_647;
    let edge = trace(vec![
        span("a", None, "execute_tool", 0, 10),
        span("b", None, "execute_tool", limit * 1000, 10),
    ]);
    let out = map(&edge);
    assert_eq!(out.calls[8], limit);
    let past = trace(vec![
        span("a", None, "execute_tool", 0, 10),
        span("b", None, "execute_tool", (limit + 1) * 1000, 10),
    ]);
    assert!(matches!(
        cat_dataset(&past, &opts()),
        Err(CatError::OutOfRange { .. })
    ));
    let t0_edge = 4_294_967_296_i64;
    let mut at_edge = trace(vec![span("a", None, "execute_tool", 0, 10)]);
    at_edge.spans[0].start_ms = t0_edge * 1000;
    at_edge.spans[0].end_ms = t0_edge * 1000 + 10;
    assert_eq!(map(&at_edge).t0, t0_edge);
    at_edge.spans[0].start_ms += 1000;
    at_edge.spans[0].end_ms += 1000;
    assert!(matches!(
        cat_dataset(&at_edge, &opts()),
        Err(CatError::OutOfRange { .. })
    ));
}

#[test]
fn an_empty_error_type_is_not_a_failure() {
    let mut empty = call("e", None, 0);
    empty.error_type = Some(String::new());
    let out = map(&trace(vec![empty]));
    assert_eq!(out.calls[4] & 2, 0);
    assert!(out.fails.is_empty());
}

#[test]
fn the_tool_name_falls_back_to_the_span_name() {
    let mut none = call("none", None, 0);
    none.tool_name = None;
    none.name = "Span None".into();
    let mut empty = call("empty", None, 100);
    empty.tool_name = Some(String::new());
    empty.name = "Span Empty".into();
    let out = map(&trace(vec![none, empty]));
    assert_eq!(out.tools, vec!["Span None", "Span Empty"]);
}

#[test]
fn a_codex_session_id_is_its_last_eight_characters() {
    let mut data = trace(vec![call("c", None, 0)]);
    let mut codex = session("019a0000-0000-7000-8000-0000000005ab", "conv");
    codex.provider = "codex".into();
    data.sessions = vec![codex];
    let out = map(&data);
    assert_eq!(out.sessions[0].id, "000005ab");
    assert_eq!(out.sessions[0].uid, "019a0000-0000-7000-8000-0000000005ab");
}

#[test]
fn shell_file_and_agent_tools_follow_cats_table() {
    let named = |name: &str| {
        let mut tool = call(name, None, 0);
        tool.tool_name = Some(name.into());
        tool
    };
    let names = [
        "write_stdin",
        "Monitor",
        "view_image",
        "Workflow",
        "SendMessage",
        "TaskStop",
        "TaskOutput",
        "list_agents",
        "send_input",
        "resume_agent",
        "wait_agent",
        "close_agent",
    ];
    let out = map(&trace(names.iter().map(|n| named(n)).collect()));
    let kinds: Vec<i64> = out.calls.chunks(8).map(|c| c[2]).collect();
    assert_eq!(kinds, vec![0, 0, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2]);
}
