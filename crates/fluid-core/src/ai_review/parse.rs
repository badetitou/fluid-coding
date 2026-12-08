//! Reads the agent's answer (#319). Tolerant of what models do around JSON (a code fence, a sentence
//! before or after), strict about what a finding is. It reads text and trusts nothing: grounding and
//! the taxonomy are checked afterwards in `assemble`.

use serde_json::Value;

use super::AiReviewError;

/// Findings read from one answer are capped here, whatever the budget says: a runaway answer cannot
/// make the server hold or hash an unbounded list. The rest count as malformed.
const MAX_ITEMS: usize = 500;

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

/// End index (exclusive) of the balanced `{...}` or `[...]` that starts at `start`, honouring strings.
fn balanced_end(bytes: &[u8], start: usize) -> Option<usize> {
    let (mut depth, mut in_string, mut escaped) = (0usize, false, false);
    for (offset, byte) in bytes[start..].iter().enumerate() {
        if in_string {
            match (escaped, *byte) {
                (true, _) => escaped = false,
                (false, b'\\') => escaped = true,
                (false, b'"') => in_string = false,
                _ => {}
            }
            continue;
        }
        match byte {
            b'"' => in_string = true,
            b'{' | b'[' => depth += 1,
            b'}' | b']' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(start + offset + 1);
                }
            }
            _ => {}
        }
    }
    None
}

/// The values of the text that are balanced JSON starting with `open`, outermost first, in order.
fn candidates(text: &str, open: u8) -> Vec<Value> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] != open {
            at += 1;
            continue;
        }
        match balanced_end(bytes, at).and_then(|end| {
            serde_json::from_str::<Value>(&text[at..end])
                .ok()
                .map(|value| (end, value))
        }) {
            Some((end, value)) => {
                found.push(value);
                at = end;
            }
            None => at += 1,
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
