use super::*;
use crate::{ChatSession, ChatTurn, TokenUsage, TrustMode};

fn usage(input: u64, output: u64, cache_read: u64) -> TokenUsage {
    TokenUsage {
        input,
        output,
        cache_read,
        ..Default::default()
    }
}

fn session(task: &str, turns: Vec<ChatTurn>) -> ChatSession {
    ChatSession {
        id: "chat".into(),
        title: "chat".into(),
        created_at: "2026-12-01T10:00:00Z".into(),
        updated_at: "2026-12-01T10:05:00Z".into(),
        task_key: task.into(),
        agent: "fake".into(),
        trust: TrustMode::Task,
        turns,
    }
}

fn turn(model: Option<&str>, usage: Option<TokenUsage>) -> ChatTurn {
    ChatTurn {
        prompt: "p".into(),
        agent_session: String::new(),
        messages: Vec::new(),
        patches: Vec::new(),
        narrative: None,
        created_at: "2026-12-01T10:00:00Z".into(),
        pending: false,
        tools: Vec::new(),
        attachments: Vec::new(),
        context: None,
        model: model.map(str::to_string),
        usage,
        started_at: None,
        ended_at: None,
        cost: None,
    }
}

fn close_to(actual: Option<Cost>, expected: f64) {
    let cost = actual.expect("a priced turn");
    assert_eq!(cost.currency, "USD");
    assert!(
        (cost.amount - expected).abs() < 1e-9,
        "expected {expected}, got {}",
        cost.amount
    );
}

#[test]
fn a_full_model_id_prices_input_output_and_cache_read() {
    let table = PriceTable::builtin();
    // 1200 * 3/M + 340 * 15/M + 800 * 0.30/M = 0.00894 USD.
    close_to(
        estimate_turn_cost(
            Some("claude-sonnet-5-5"),
            Some(&usage(1_200, 340, 800)),
            &table,
        ),
        0.00894,
    );
}

#[test]
fn an_alias_prices_the_same_as_the_full_id() {
    let table = PriceTable::builtin();
    let alias = estimate_turn_cost(Some("sonnet"), Some(&usage(1_200, 340, 800)), &table);
    let id = estimate_turn_cost(
        Some("claude-sonnet-5-5"),
        Some(&usage(1_200, 340, 800)),
        &table,
    );
    assert_eq!(alias, id);
}

#[test]
fn a_provider_prefixed_id_and_an_uppercase_alias_resolve() {
    let table = PriceTable::builtin();
    close_to(
        estimate_turn_cost(
            Some("github-copilot/claude-haiku-5.5"),
            Some(&usage(2_000_000, 0, 0)),
            &table,
        ),
        2.0,
    );
    close_to(
        estimate_turn_cost(Some("  OPUS  "), Some(&usage(1_000_000, 0, 0)), &table),
        15.0,
    );
}

#[test]
fn cache_read_alone_uses_the_cache_rate() {
    let table = PriceTable::builtin();
    close_to(
        estimate_turn_cost(Some("haiku"), Some(&usage(0, 0, 1_000_000)), &table),
        0.10,
    );
}

#[test]
fn a_missing_usage_model_or_price_gives_no_number() {
    let table = PriceTable::builtin();
    assert_eq!(estimate_turn_cost(Some("sonnet"), None, &table), None);
    assert_eq!(
        estimate_turn_cost(None, Some(&usage(1, 1, 1)), &table),
        None
    );
    assert_eq!(
        estimate_turn_cost(Some("mystery-model"), Some(&usage(1, 1, 1)), &table),
        None
    );
    // The provider's `default` hides the real model: no figure is better than a wrong one.
    assert_eq!(
        estimate_turn_cost(Some("default"), Some(&usage(1, 1, 1)), &table),
        None
    );
}

#[test]
fn an_estimate_is_deterministic() {
    let table = PriceTable::builtin();
    let run = || estimate_turn_cost(Some("sonnet"), Some(&usage(1_200, 340, 800)), &table);
    assert_eq!(run(), run());
}

#[test]
fn a_task_total_counts_the_turns_left_out() {
    let table = PriceTable::builtin();
    let sessions = [
        session(
            "local:1",
            vec![
                turn(Some("sonnet"), Some(usage(1_000_000, 0, 0))),
                turn(Some("unknown"), Some(usage(1, 1, 1))),
                turn(None, None),
            ],
        ),
        session(
            "local:2",
            vec![turn(Some("sonnet"), Some(usage(1_000_000, 0, 0)))],
        ),
    ];
    let cost = estimate_task_cost(&sessions, "local:1", &table).expect("a task cost");
    assert_eq!(cost.priced_turns, 1);
    assert_eq!(cost.unpriced_turns, 2);
    close_to(Some(cost.total), 3.0);
    assert!(estimate_task_cost(&sessions, "local:none", &table).is_none());
}

#[test]
fn a_task_without_turns_has_no_cost_field() {
    let table = PriceTable::builtin();
    assert_eq!(estimate_task_cost(&[], "local:1", &table), None);
    assert_eq!(
        estimate_task_cost(&[session("local:1", Vec::new())], "local:1", &table),
        None
    );
}

#[test]
fn an_override_table_reprices_an_alias() {
    let mut table = PriceTable {
        currency: "EUR".into(),
        ..PriceTable::builtin()
    };
    table.models.push(ModelPrice {
        name: "sonnet".into(),
        rates: TokenRates {
            input: 1.0,
            output: 1.0,
            cache_read: 1.0,
        },
    });
    table.validate().expect("valid override");
    let cost = estimate_turn_cost(Some("sonnet"), Some(&usage(1_000_000, 0, 0)), &table)
        .expect("priced by the override");
    assert_eq!(cost.currency, "EUR");
    assert_eq!(cost.amount, 1.0);
}

#[test]
fn a_malformed_table_is_refused() {
    let mut table = PriceTable::builtin();
    table.currency = String::new();
    assert_eq!(table.validate(), Err(PriceTableError::InvalidCurrency));
    let mut table = PriceTable::builtin();
    table.models[0].rates.input = f64::NAN;
    assert!(matches!(
        table.validate(),
        Err(PriceTableError::InvalidRate { .. })
    ));
    let mut table = PriceTable::builtin();
    table.models.push(table.models[0].clone());
    assert!(matches!(
        table.validate(),
        Err(PriceTableError::DuplicateName(_))
    ));
}
