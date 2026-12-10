//! Glob and regex compilation for rules. Both end as a bounded `Regex`; an invalid pattern is a typed error.

use regex::{Regex, RegexBuilder};

use super::{TagError, TagErrorCode};

/// Compiled regexes stay small: a rule is user input.
const SIZE_LIMIT: usize = 1 << 20;

fn build(source: &str) -> Result<Regex, regex::Error> {
    RegexBuilder::new(source).size_limit(SIZE_LIMIT).build()
}

/// `*` within a segment, `**` across segments, `?`, `[set]`, `{a,b}` alternatives.
pub(super) fn glob(pattern: &str) -> Result<Regex, TagError> {
    if pattern.trim().is_empty() {
        return Err(TagError::new(
            TagErrorCode::EmptyPattern,
            "Pattern is empty",
        ));
    }
    let invalid =
        |why: &str| TagError::new(TagErrorCode::InvalidGlob, format!("Invalid glob: {why}"));
    let chars: Vec<char> = pattern.chars().collect();
    let (mut out, mut depth, mut i) = (String::from("^"), 0usize, 0usize);
    while i < chars.len() {
        match chars[i] {
            '*' if chars.get(i + 1) == Some(&'*') => {
                out.push_str(".*");
                i += 1;
            }
            '*' => out.push_str("[^/]*"),
            '?' => out.push_str("[^/]"),
            c @ ('[' | ']') => out.push(c),
            '{' => {
                depth += 1;
                out.push_str("(?:");
            }
            '}' => {
                depth = depth
                    .checked_sub(1)
                    .ok_or_else(|| invalid("unmatched `}`"))?;
                out.push(')');
            }
            ',' if depth > 0 => out.push('|'),
            c => out.push_str(&regex::escape(&c.to_string())),
        }
        i += 1;
    }
    if depth != 0 {
        return Err(invalid("unclosed `{`"));
    }
    out.push('$');
    build(&out).map_err(|_| invalid("the pattern does not compile"))
}

/// A regular expression over names.
pub(super) fn name_regex(pattern: &str) -> Result<Regex, TagError> {
    if pattern.is_empty() {
        return Err(TagError::new(
            TagErrorCode::EmptyPattern,
            "Pattern is empty",
        ));
    }
    build(pattern).map_err(|error| {
        let why = error.to_string();
        let last = why.lines().last().unwrap_or("").trim().to_string();
        TagError::new(TagErrorCode::InvalidRegex, format!("Invalid regex: {last}"))
    })
}
