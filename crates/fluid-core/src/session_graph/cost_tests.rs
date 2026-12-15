use super::*;
use crate::{Cost, PriceTable};

fn span(model: Option<&str>, tokens: Option<TokenUsage>) -> TraceSpan {
    TraceSpan {
        span_id: "s".into(),
        response_model: model.map(str::to_string),
        tokens,
        ..Default::default()
    }
}

fn usage(input: u64, output: u64, cache_read: u64, cache_write: u64) -> TokenUsage {
    TokenUsage {
        input,
        output,
        cache_read,
        cache_write,
        reasoning_output: 0,
    }
}

#[test]
fn a_priced_model_gets_a_cost_from_the_table() {
    let table = PriceTable::builtin();
    let cost = span(
        Some("claude-sonnet-5-5"),
        Some(usage(1_000_000, 1_000_000, 0, 0)),
    )
    .estimated_cost(&table)
    .expect("priced");
    assert_eq!(cost.currency, "USD");
    assert_eq!(cost.amount, 18.0);
}

#[test]
fn the_request_model_prices_a_span_with_no_response_model() {
    let mut priced = span(None, Some(usage(1_000_000, 0, 0, 0)));
    priced.request_model = Some("claude-sonnet-5-5".into());
    assert_eq!(
        priced
            .estimated_cost(&PriceTable::builtin())
            .map(|c| c.amount),
        Some(3.0)
    );
}

#[test]
fn an_unpriced_model_or_missing_usage_has_no_cost_never_zero() {
    let table = PriceTable::builtin();
    assert!(
        span(Some("mystery-model"), Some(usage(10, 10, 0, 0)))
            .estimated_cost(&table)
            .is_none()
    );
    assert!(
        span(Some("claude-sonnet-5-5"), None)
            .estimated_cost(&table)
            .is_none()
    );
    assert!(
        span(None, Some(usage(10, 10, 0, 0)))
            .estimated_cost(&table)
            .is_none()
    );
}

#[test]
fn cache_write_tokens_add_nothing_until_the_table_has_a_rate() {
    let table = PriceTable::builtin();
    let without = span(Some("claude-sonnet-5-5"), Some(usage(1000, 500, 200, 0)));
    let with = span(
        Some("claude-sonnet-5-5"),
        Some(usage(1000, 500, 200, 9_999_999)),
    );
    assert_eq!(without.estimated_cost(&table), with.estimated_cost(&table));
}

#[test]
fn serving_replaces_a_stale_cost_and_the_field_is_omitted_when_absent() {
    let table = PriceTable::builtin();
    let mut stale = span(Some("mystery-model"), Some(usage(1, 1, 0, 0)));
    stale.cost = Some(Cost {
        currency: "USD".into(),
        amount: 99.0,
    });
    let trace = SessionTrace {
        sessions: vec![],
        spans: vec![stale],
    }
    .with_costs(&table);
    assert!(trace.spans[0].cost.is_none());
    let json = serde_json::to_string(&trace.spans[0]).expect("encode");
    assert!(!json.contains("cost"));
}
