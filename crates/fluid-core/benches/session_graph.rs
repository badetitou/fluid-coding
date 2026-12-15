//! Budget check for the pure trace → graph transform: 10k spans in one lane.

use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use fluid_core::{GraphOptions, SessionTrace, TraceSession, TraceSpan, build_session_graph};

fn span(index: usize) -> TraceSpan {
    let operation = match index % 5 {
        0 => "chat",
        1 => "execute_tool",
        _ => "message",
    };
    let parent = if index == 0 || index % 3 == 0 {
        None
    } else {
        Some(format!("span-{}", index - 1))
    };
    TraceSpan {
        span_id: format!("span-{index}"),
        parent_span_id: parent,
        trace_id: "bench-trace".into(),
        conversation_id: Some("bench-conv".into()),
        session_id: Some("bench-session".into()),
        operation: operation.into(),
        name: format!("span {index}"),
        agent_name: Some("fluid".into()),
        provider_name: Some("claude-code".into()),
        start_ms: index as i64,
        end_ms: index as i64 + 1,
        duration_ms: 1,
        tokens: None,
        error_type: None,
        tool_name: if operation == "execute_tool" {
            Some("read_file".into())
        } else {
            None
        },
        tool_call_id: None,
        content_ref: None,
        attributes: Vec::new(),
        ..Default::default()
    }
}

fn trace_with_spans(count: usize) -> SessionTrace {
    let session = TraceSession {
        id: "bench-session".into(),
        title: "Benchmark session".into(),
        agent: "fluid".into(),
        provider: "claude-code".into(),
        conversation_id: Some("bench-conv".into()),
        start_ms: 0,
        end_ms: count as i64,
    };
    SessionTrace {
        sessions: vec![session],
        spans: (0..count).map(span).collect(),
    }
}

fn build_graph(c: &mut Criterion) {
    let trace = trace_with_spans(10_000);
    let options = GraphOptions {
        max_nodes: 1_000,
        ..GraphOptions::default()
    };
    c.bench_function("build_session_graph_10k_spans", |b| {
        b.iter(|| build_session_graph(black_box(&trace), black_box(&options)))
    });
}

criterion_group!(benches, build_graph);
criterion_main!(benches);
