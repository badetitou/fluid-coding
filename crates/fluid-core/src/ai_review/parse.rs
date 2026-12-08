//! Reads the agent's answer (#319). Tolerant of what models do around JSON (a code fence, a sentence
//! before or after), strict about what a finding is. It reads text and trusts nothing: grounding and
//! the taxonomy are checked afterwards in `assemble`.

use serde_json::Value;

use super::AiReviewError;

/// Findings read from one answer are capped here, whatever the budget says: a runaway answer cannot
/// make the server hold or hash an unbounded list. The rest count as malformed.
const MAX_ITEMS: usize = 500;

/// How many openers of one kind are tried per answer. Each failing try is a few steps (serde stops at the
/// first syntax error and at its depth limit of 128), so this bounds the whole scan; prose with more
/// than this many unparseable braces is not an answer.
const MAX_STARTS: usize = 10_000;

/// The longest answer text read, in bytes. A longer one is `unparseable_answer` before any parsing:
/// the cost of reading is bounded by this, not by what the agent sends.
pub const MAX_ANSWER_BYTES: usize = 256 * 1024;

/// One finding as the model wrote it, before any check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawFinding {
    pub rule: String,
    pub path: String,
    pub line: u32,
    pub side: Option<String>,
    pub message: String,
    pub confidence: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Parsed {
    pub items: Vec<RawFinding>,
    /// Entries that are not a finding (wrong type, missing field) or past [`MAX_ITEMS`].
    pub malformed: u32,
}

/// The values of the text that are JSON starting with `open`, outermost first, in order. Each start is
/// read by `serde_json`, which stops at the first syntax error and at its nesting limit, so a text of
/// 100 KB of `{` or `[` costs a few steps per byte, not a scan to the end of the text for each one.
fn candidates(text: &str, open: u8) -> Vec<Value> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let (mut at, mut tried) = (0, 0);
    while let Some(offset) = bytes[at..].iter().position(|byte| *byte == open) {
        tried += 1;
        if tried > MAX_STARTS {
            break;
        }
        let start = at + offset;
        // `open` is an ASCII byte: `start` is a character boundary.
        let mut stream = serde_json::Deserializer::from_str(&text[start..]).into_iter::<Value>();
        match stream.next() {
            Some(Ok(value)) => {
                found.push(value);
                at = start + stream.byte_offset().max(1);
            }
            _ => at = start + 1,
        }
    }
    found
}

fn item(value: &Value) -> Option<RawFinding> {
    let text = |key: &str| value.get(key).and_then(Value::as_str).map(str::to_string);
    let line = match value.get("line")? {
        Value::Number(number) => number.as_u64()?,
        Value::String(text) => text.trim().parse().ok()?,
        _ => return None,
    };
    Some(RawFinding {
        rule: text("rule")?,
        path: text("path")?,
        line: u32::try_from(line).ok()?,
        side: text("side"),
        message: text("message")?,
        confidence: text("confidence"),
    })
}

fn read_list(list: &[Value]) -> Parsed {
    let mut parsed = Parsed::default();
    for (n, value) in list.iter().enumerate() {
        match item(value).filter(|_| n < MAX_ITEMS) {
            Some(found) => parsed.items.push(found),
            None => parsed.malformed += 1,
        }
    }
    parsed
}

/// The findings of an answer. Of the JSON objects in the text with a `findings` list, the last one wins
/// (a model that thinks aloud answers last); without one, the last JSON array of objects is the list.
/// No such value is `unparseable_answer`, never an empty answer: "no findings" has to be said as
/// `{"findings":[]}`.
pub fn parse_answer(text: &str) -> Result<Parsed, AiReviewError> {
    if text.len() > MAX_ANSWER_BYTES {
        return Err(AiReviewError::UnparseableAnswer(format!(
            "the answer is {} KiB, over the {} KiB it is read up to",
            text.len() / 1024,
            MAX_ANSWER_BYTES / 1024
        )));
    }
    let listed = candidates(text, b'{')
        .into_iter()
        .rev()
        .find_map(|value| value.get("findings").and_then(Value::as_array).cloned());
    let list = listed.or_else(|| {
        candidates(text, b'[').into_iter().rev().find_map(|value| {
            value
                .as_array()
                .filter(|a| a.iter().all(Value::is_object))
                .cloned()
        })
    });
    list.map(|list| read_list(&list)).ok_or_else(|| {
        AiReviewError::UnparseableAnswer(if text.trim().is_empty() {
            "the agent answered with no text".into()
        } else {
            "no JSON object with a `findings` list was found in it".into()
        })
    })
}

#[cfg(test)]
#[path = "parse_tests.rs"]
mod tests;
