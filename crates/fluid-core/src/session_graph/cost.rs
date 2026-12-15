//! Span-level cost (`fluid.cost.usd`, ADR-0085 point 5). Derived when a trace is served, the same
//! way a turn's cost is (`ChatSession::with_costs`); never stored in a trace file.

use super::model::{SessionTrace, TraceSpan};
use crate::{Cost, PriceTable, estimate_turn_cost};

impl TraceSpan {
    /// The span's cost from its response model (else its request model) and its token usage, using
    /// the same estimate as a turn. No model, no usage or an unpriced model gives `None`, never zero.
    ///
    /// Cache-write tokens are priced at zero: the price table has no cache-write rate yet, so they
    /// add nothing to the amount. The figure is therefore a lower bound for spans that wrote cache.
    pub fn estimated_cost(&self, table: &PriceTable) -> Option<Cost> {
        let model = self
            .response_model
            .as_deref()
            .or(self.request_model.as_deref());
        estimate_turn_cost(model, self.tokens.as_ref(), table)
    }

    /// This span with its cost recomputed from `table`, replacing any value it arrived with.
    pub fn with_cost(mut self, table: &PriceTable) -> Self {
        self.cost = self.estimated_cost(table);
        self
    }
}

impl SessionTrace {
    /// Every span priced from `table`. Call it where the trace is served, not where it is stored.
    pub fn with_costs(mut self, table: &PriceTable) -> Self {
        self.spans = self
            .spans
            .into_iter()
            .map(|span| span.with_cost(table))
            .collect();
        self
    }
}
