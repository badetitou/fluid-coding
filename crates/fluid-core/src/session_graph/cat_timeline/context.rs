//! What every step shares: the spans, their forest, the output session of each span, `t0` and the
//! order spans are listed in.

use super::super::model::TraceSpan;
use super::error::CatError;
use super::tree::{Tree, at};

/// CAT reads a time within 10^11 seconds of `t0`, a call's start within 2^31 - 1 seconds, and
/// `t0` itself in `0..=2^32`.
const TIME_LIMIT: i64 = 100_000_000_000;
const CALL_START_LIMIT: i64 = 2_147_483_647;
const T0_LIMIT: i64 = 4_294_967_296;
const MAX_SAFE: i64 = 9_007_199_254_740_991;

pub(super) struct Ctx<'a> {
    pub spans: &'a [TraceSpan],
    pub tree: Tree,
    /// Output session index of each span.
    pub session: Vec<usize>,
    pub t0: i64,
    /// Span indexes by start (ms), then by span order.
    pub order: Vec<usize>,
}

impl<'a> Ctx<'a> {
    pub(super) fn new(
        spans: &'a [TraceSpan],
        tree: Tree,
        session: Vec<usize>,
    ) -> Result<Self, CatError> {
        let earliest = spans
            .iter()
            .map(|span| span.start_ms)
            .min()
            .ok_or(CatError::NoSpans)?;
        let t0 = earliest.div_euclid(1000);
        if !(0..=T0_LIMIT).contains(&t0) {
            return Err(CatError::range(format!(
                "t0 of {t0} s is outside 0..={T0_LIMIT}"
            )));
        }
        let mut order: Vec<usize> = (0..spans.len()).collect();
        order.sort_by_key(|&index| (spans.get(index).map_or(0, |span| span.start_ms), index));
        Ok(Self {
            spans,
            tree,
            session,
            t0,
            order,
        })
    }

    pub(super) fn span(&self, index: usize) -> Option<&TraceSpan> {
        self.spans.get(index)
    }

    pub(super) fn session_of(&self, index: usize) -> usize {
        at(&self.session, index, 0)
    }

    /// Whole seconds after `t0`: `floor((ms - t0 * 1000) / 1000)`.
    fn seconds(&self, ms: i64) -> Result<i64, CatError> {
        self.t0
            .checked_mul(1000)
            .and_then(|base| ms.checked_sub(base))
            .map(|delta| delta.div_euclid(1000))
            .ok_or_else(|| CatError::range(format!("time {ms} ms overflows")))
    }

    /// A time CAT draws: within 10^11 seconds of `t0`.
    pub(super) fn time(&self, ms: i64) -> Result<i64, CatError> {
        let seconds = self.seconds(ms)?;
        if seconds.abs() > TIME_LIMIT {
            return Err(CatError::range(format!(
                "a time of {seconds} s after t0 is beyond {TIME_LIMIT} s"
            )));
        }
        Ok(seconds)
    }

    /// A call's start: 0 to 2^31 - 1 seconds after `t0`.
    pub(super) fn call_start(&self, ms: i64) -> Result<i64, CatError> {
        let seconds = self.seconds(ms)?;
        if !(0..=CALL_START_LIMIT).contains(&seconds) {
            return Err(CatError::range(format!(
                "a call starts {seconds} s after t0, beyond {CALL_START_LIMIT} s"
            )));
        }
        Ok(seconds)
    }
}

/// A duration in tenths of a second: `round(duration_ms / 100)`, half up.
pub(super) fn tenths(duration_ms: u64) -> Result<i64, CatError> {
    let whole = duration_ms / 100;
    let rounded = if duration_ms % 100 >= 50 {
        whole.saturating_add(1)
    } else {
        whole
    };
    i64::try_from(rounded)
        .ok()
        .filter(|&value| value <= MAX_SAFE)
        .ok_or_else(|| CatError::range(format!("a duration of {duration_ms} ms is too long")))
}

/// The largest cost written, in US dollars: as many whole micro-dollars as a JavaScript number
/// holds exactly. A larger sum is clamped to it, never collapsed to 0.
const MAX_COST: f64 = MAX_SAFE as f64 / 1_000_000.0;

/// Money rounded to six decimals: a non-finite or negative amount counts as 0, and one above
/// `MAX_COST` is clamped to it.
pub(super) fn money(amount: f64) -> f64 {
    if !amount.is_finite() || amount <= 0.0 {
        return 0.0;
    }
    (amount.min(MAX_COST) * 1_000_000.0).round() / 1_000_000.0
}

/// A token figure CAT's JavaScript reads exactly: clamped at 2^53 - 1.
pub(super) fn figure(tokens: u64) -> u64 {
    tokens.min(MAX_SAFE.unsigned_abs())
}

/// An index as CAT's integer; a failure is a typed error, never a wrong default.
pub(super) fn index_i64(value: usize, what: &str) -> Result<i64, CatError> {
    i64::try_from(value).map_err(|_| CatError::range(format!("{what} {value} does not fit")))
}

/// A prompt index as CAT's integer, or -1 when the span has no prompt.
pub(super) fn prompt_i64(found: Option<usize>) -> Result<i64, CatError> {
    found.map_or(Ok(-1), |value| index_i64(value, "prompt"))
}

/// The span's cost in US dollars; any other currency or no cost counts as 0.
pub(super) fn usd(span: &TraceSpan) -> f64 {
    span.cost
        .as_ref()
        .filter(|cost| cost.currency.eq_ignore_ascii_case("USD"))
        .map_or(0.0, |cost| money(cost.amount))
}
