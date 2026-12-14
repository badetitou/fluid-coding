//! Pure cost estimates from recorded token usage (#376). No clock, no I/O, no guessing: a missing
//! model, a missing usage or a name with no price gives no number at all.

use serde::{Deserialize, Serialize};

use crate::TokenUsage;

/// Rates in currency per one million tokens. Cache write is not recorded today, so it has no rate.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TokenRates {
    pub input: f64,
    pub output: f64,
    pub cache_read: f64,
}

/// One priced name and its rates. `name` can be an alias, a full id or a provider-prefixed id.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ModelPrice {
    pub name: String,
    pub rates: TokenRates,
}

/// A versioned price table: currency plus one rate per known model name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PriceTable {
    /// ISO currency code, usually `USD`. The amount in a [`Cost`] is always in this currency.
    pub currency: String,
    pub models: Vec<ModelPrice>,
}

/// An estimate, not a bill: the amount is in `currency`, rounded to six decimals.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Cost {
    pub currency: String,
    pub amount: f64,
}

/// A task total and the turns behind it. `unpriced_turns` is never silently folded into the total.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TaskCost {
    /// Estimate, not an invoice. Only priced turns contribute to it.
    pub total: Cost,
    pub priced_turns: usize,
    pub unpriced_turns: usize,
}

/// The Claude aliases the chat selector offers (#369). They resolve to the built-in default ids;
/// an override table can still give each alias its own entry. `default` is deliberately absent:
/// the real model behind it is unknown, so it stays unpriced.
pub const MODEL_ALIASES: &[(&str, &str)] = &[
    ("opus", "claude-opus-4-8"),
    ("sonnet", "claude-sonnet-5-5"),
    ("haiku", "claude-haiku-4-5-20251001"),
];

/// Why a repository price file cannot be used.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PriceTableError {
    #[error("currency must be a non-blank code")]
    InvalidCurrency,
    #[error("price for {name} has an invalid {field} rate")]
    InvalidRate { name: String, field: &'static str },
    #[error("duplicate model price for {0}")]
    DuplicateName(String),
}

impl PriceTable {
    /// Built-in rates, versioned with the code. Published per-million-token rates used as estimates;
    /// the owner can override them with `.fluid/prices.json` without a release.
    pub fn builtin() -> Self {
        let sonnet = TokenRates {
            input: 3.0,
            output: 15.0,
            cache_read: 0.30,
        };
        let opus = TokenRates {
            input: 15.0,
            output: 75.0,
            cache_read: 1.50,
        };
        let haiku = TokenRates {
            input: 1.0,
            output: 5.0,
            cache_read: 0.10,
        };
        Self {
            currency: "USD".into(),
            models: vec![
                ModelPrice {
                    name: "claude-sonnet-5-5".into(),
                    rates: sonnet,
                },
                ModelPrice {
                    name: "claude-sonnet-4-6".into(),
                    rates: sonnet,
                },
                ModelPrice {
                    name: "claude-opus-4-8".into(),
                    rates: opus,
                },
                ModelPrice {
                    name: "claude-haiku-4-5-20251001".into(),
                    rates: haiku,
                },
                ModelPrice {
                    name: "claude-haiku-5.5".into(),
                    rates: haiku,
                },
            ],
        }
    }

    /// Refuses an unusable table before it can produce a wrong figure.
    pub fn validate(&self) -> Result<(), PriceTableError> {
        if self.currency.trim().is_empty() {
            return Err(PriceTableError::InvalidCurrency);
        }
        let mut names = std::collections::BTreeSet::new();
        for priced in &self.models {
            let key = priced.name.trim().to_ascii_lowercase();
            if key.is_empty() || !names.insert(key) {
                return Err(PriceTableError::DuplicateName(priced.name.clone()));
            }
            for (field, rate) in [
                ("input", priced.rates.input),
                ("output", priced.rates.output),
                ("cacheRead", priced.rates.cache_read),
            ] {
                if !rate.is_finite() || rate < 0.0 {
                    return Err(PriceTableError::InvalidRate {
                        name: priced.name.clone(),
                        field,
                    });
                }
            }
        }
        Ok(())
    }

    /// Pure lookup: trim, lowercase, drop a provider prefix, then resolve a known alias. An exact
    /// entry wins, so an override table can price a name differently without renaming the code.
    pub fn rates_for(&self, model: &str) -> Option<TokenRates> {
        let key = model.trim().to_ascii_lowercase();
        let tail = key.rsplit('/').next().unwrap_or(&key);
        let alias = MODEL_ALIASES
            .iter()
            .find(|(name, _)| *name == key || *name == tail)
            .map(|(_, target)| *target);
        // Exact first, then provider-prefixed tail, then the alias target. An override entry for
        // `sonnet` therefore wins over the built-in id it normally resolves to.
        for candidate in [Some(key.as_str()), Some(tail), alias] {
            let Some(candidate) = candidate else { continue };
            if let Some(priced) = self
                .models
                .iter()
                .find(|priced| priced.name.trim().to_ascii_lowercase() == candidate)
            {
                return Some(priced.rates);
            }
        }
        None
    }
}

impl Default for PriceTable {
    fn default() -> Self {
        Self::builtin()
    }
}

/// Estimate one settled turn. `None` for missing usage, missing model or an unknown name; never a
/// guessed or zero figure.
pub fn estimate_turn_cost(
    model: Option<&str>,
    usage: Option<&TokenUsage>,
    table: &PriceTable,
) -> Option<Cost> {
    let usage = usage?;
    let rates = table.rates_for(model?)?;
    let amount = rates.input * usage.input as f64 / 1_000_000.0
        + rates.output * usage.output as f64 / 1_000_000.0
        + rates.cache_read * usage.cache_read as f64 / 1_000_000.0;
    Some(Cost {
        currency: table.currency.clone(),
        amount: round_money(amount),
    })
}

/// Sum the priced turns of one task. Turns with no usage, no model or an unknown name are counted
/// as unpriced; the total never pretends they cost nothing. No turns means no cost field at all.
pub fn estimate_task_cost(
    sessions: &[crate::ChatSession],
    task_key: &str,
    table: &PriceTable,
) -> Option<TaskCost> {
    let mut amount = 0.0;
    let mut priced_turns = 0;
    let mut unpriced_turns = 0;
    for session in sessions
        .iter()
        .filter(|session| session.task_key == task_key)
    {
        for turn in &session.turns {
            match estimate_turn_cost(turn.model.as_deref(), turn.usage.as_ref(), table) {
                Some(cost) => {
                    amount += cost.amount;
                    priced_turns += 1;
                }
                None => unpriced_turns += 1,
            }
        }
    }
    (priced_turns + unpriced_turns > 0).then(|| TaskCost {
        total: Cost {
            currency: table.currency.clone(),
            amount: round_money(amount),
        },
        priced_turns,
        unpriced_turns,
    })
}

fn round_money(amount: f64) -> f64 {
    (amount * 1_000_000.0).round() / 1_000_000.0
}

#[cfg(test)]
#[path = "cost_tests.rs"]
mod tests;
