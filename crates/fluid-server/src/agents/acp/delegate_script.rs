//! Recognises an opencode `execute` script that does nothing but call `tools.fluid.delegate`.
//!
//! opencode 2.4.2 wraps every MCP tool in an `execute` call whose input is a JavaScript snippet. The
//! lead's `delegate` permission is allowed at every access level (ADR-0054), so the snippet must not
//! be able to do anything else. Rather than count `tools.` occurrences, the whole script is matched
//! against the shapes opencode writes, and the call's argument must be an object of plain string
//! literals: no template interpolation, no expression, no other statement.

const CALL: &str = "tools.fluid.delegate(";

/// True when `code` is only a `delegate` call, in one of these shapes (whitespace and a trailing `;`
/// are free):
/// `await tools.fluid.delegate({..})`, `return await tools.fluid.delegate({..})`, or
/// `const|let x = await tools.fluid.delegate({..}); return x;` (the `return x` is optional).
pub(super) fn is_plain_delegate_script(code: &str) -> bool {
    let Some(start) = code.find(CALL) else {
        return false;
    };
    let Some(end) = plain_object_call_end(&code[start + CALL.len()..]) else {
        return false;
    };
    let prefix = words(&code[..start]);
    let suffix = words(&code[start + CALL.len() + end..]);
    match prefix.as_slice() {
        ["await"] | ["return", "await"] => suffix.is_empty(),
        [decl, name, "=", "await"] if matches!(*decl, "const" | "let") && is_ident(name) => {
            suffix.is_empty() || suffix == ["return", *name]
        }
        _ => false,
    }
}

/// The tokens of a statement fragment: words split on whitespace, `=` and `;` kept as tokens apart
/// from `;`, which only ends statements and is dropped.
fn words(text: &str) -> Vec<&str> {
    text.split(|c: char| c.is_whitespace() || c == ';')
        .flat_map(|part| split_keep(part, '='))
        .filter(|word| !word.is_empty())
        .collect()
}

fn split_keep(part: &str, sep: char) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = part;
    while let Some(at) = rest.find(sep) {
        out.push(&rest[..at]);
        out.push(&rest[at..at + sep.len_utf8()]);
        rest = &rest[at + sep.len_utf8()..];
    }
    out.push(rest);
    out
}

fn is_ident(word: &str) -> bool {
    let mut chars = word.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_' || c == '$')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
}

/// After `delegate(`: an object literal whose keys are `member` and `task` (each at most once, bare
/// or quoted) and whose values are string literals, then `)`. Returns the byte length up to and
/// including `)`.
fn plain_object_call_end(source: &str) -> Option<usize> {
    let mut at = skip_ws(source, 0);
    at = expect(source, at, '{')?;
    let mut seen: Vec<&str> = Vec::new();
    loop {
        at = skip_ws(source, at);
        if source[at..].starts_with('}') {
            at += 1;
            break;
        }
        let (key, next) = key(source, at)?;
        if !matches!(key, "member" | "task") || seen.contains(&key) {
            return None;
        }
        seen.push(key);
        at = expect(source, skip_ws(source, next), ':')?;
        at = string_end(source, skip_ws(source, at))?;
        at = skip_ws(source, at);
        if source[at..].starts_with(',') {
            at += 1;
        } else if !source[at..].starts_with('}') {
            return None;
        }
    }
    let at = expect(source, skip_ws(source, at), ')')?;
    (seen.len() == 2).then_some(at)
}

fn skip_ws(source: &str, at: usize) -> usize {
    at + source[at..].len() - source[at..].trim_start().len()
}

fn expect(source: &str, at: usize, c: char) -> Option<usize> {
    source[at..].starts_with(c).then_some(at + c.len_utf8())
}

/// A bare identifier key, or a quoted one; returns the key and the index after it.
fn key(source: &str, at: usize) -> Option<(&str, usize)> {
    let rest = &source[at..];
    if let Some(quote) = rest.chars().next().filter(|c| matches!(c, '"' | '\'')) {
        let close = rest[1..].find(quote)?;
        return Some((&rest[1..1 + close], at + close + 2));
    }
    let len = rest
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(rest.len());
    (len > 0).then(|| (&rest[..len], at + len))
}

/// The index after a string literal starting at `at`. Backtick strings are accepted only without
/// `${`, so no interpolated expression can run.
fn string_end(source: &str, at: usize) -> Option<usize> {
    let rest = &source[at..];
    let quote = rest
        .chars()
        .next()
        .filter(|c| matches!(c, '"' | '\'' | '`'))?;
    let mut chars = rest.char_indices().skip(1);
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => {
                chars.next()?;
            }
            '$' if quote == '`' && rest[i + 1..].starts_with('{') => return None,
            c if c == quote => return Some(at + i + 1),
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::is_plain_delegate_script;

    const RECORDED: &str = "const result = await tools.fluid.delegate({\n  member: \"reviewer\",\n  task: \"Count the files in the repo root (not .git) and report the number\"\n});\nreturn result;";

    #[test]
    fn the_recorded_opencode_script_is_a_plain_delegate() {
        assert!(is_plain_delegate_script(RECORDED));
    }

    #[test]
    fn the_short_shapes_are_plain_delegates() {
        for code in [
            "await tools.fluid.delegate({member: 'a', task: 'b'})",
            "return await tools.fluid.delegate({ \"member\": \"a\", \"task\": `b` });",
            "let x = await tools.fluid.delegate({task: \"b\", member: \"a\",});",
        ] {
            assert!(is_plain_delegate_script(code), "{code}");
        }
    }

    #[test]
    fn anything_else_in_the_script_is_refused() {
        for code in [
            // Another statement before or after the call.
            "await fetch('http://x'); const r = await tools.fluid.delegate({member:'a',task:'b'}); return r;",
            "const r = await tools.fluid.delegate({member:'a',task:'b'}); require('fs').rmSync('.'); return r;",
            "const r = await tools.fluid.delegate({member:'a',task:'b'}); return other;",
            // Expressions inside the argument.
            "await tools.fluid.delegate({member: 'a', task: `${process.exit()}`})",
            "await tools.fluid.delegate({member: 'a', task: 'b' + doSomething()})",
            "await tools.fluid.delegate({member: 'a', task: 'b', extra: 'c'})",
            "await tools.fluid.delegate({member: 'a'})",
            "await tools.fluid.delegate(args)",
            // Not a delegate call at all.
            "await tools.shell.run({cmd: 'ls'})",
            "",
        ] {
            assert!(!is_plain_delegate_script(code), "{code}");
        }
    }
}
