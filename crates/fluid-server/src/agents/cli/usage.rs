//! Token usage printed by CLIs that export no telemetry. `ollama run --verbose` ends its stderr
//! with `prompt eval count: N token(s)` and `eval count: N token(s)` after its spinner escapes.

use fluid_core::session_graph::TokenUsage;

/// The usage `ollama run --verbose` printed, or `None` when it printed no count.
pub(super) fn ollama_usage(stderr: &str) -> Option<TokenUsage> {
    let mut input = None;
    let mut output = None;
    for line in stderr.split(['\n', '\r']) {
        // The counts follow cursor escapes on the same line, so match the label anywhere in it.
        if let Some(rest) = after(line, "prompt eval count:") {
            input = count(rest);
        } else if let Some(rest) = after(line, "eval count:") {
            output = count(rest);
        }
    }
    (input.is_some() || output.is_some()).then(|| TokenUsage {
        input: input.unwrap_or(0),
        output: output.unwrap_or(0),
        cache_read: 0,
    })
}

fn after<'a>(line: &'a str, label: &str) -> Option<&'a str> {
    line.find(label).map(|index| &line[index + label.len()..])
}

fn count(rest: &str) -> Option<u64> {
    rest.split_whitespace().next()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_counts_after_the_spinner_escapes() {
        let stderr = "\u{1b}[?25l\u{1b}[?25htotal duration:       13.9s\nload duration: 1ms\n\
                      prompt eval count:    16 token(s)\nprompt eval rate: 211 tokens/s\n\
                      eval count:           960 token(s)\neval duration: 13.8s\n";
        assert_eq!(
            ollama_usage(stderr),
            Some(TokenUsage {
                input: 16,
                output: 960,
                cache_read: 0
            })
        );
    }

    #[test]
    fn no_counts_is_no_usage() {
        assert_eq!(ollama_usage("Error: model not found"), None);
        assert_eq!(ollama_usage(""), None);
    }
}
