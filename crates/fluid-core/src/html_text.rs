//! HTML to visible text (ADR-0052): what an agent reads from a fetched page. Scripts, styles and
//! comments are dropped, block tags become spaces, entities are decoded. Pure, no I/O.

/// Tags whose content is never visible text.
const RAW_TEXT_TAGS: &[&str] = &["script", "style", "noscript", "template", "title"];

/// Tags that start a new line of text.
const BLOCK_TAGS: &[&str] = &[
    "address",
    "article",
    "aside",
    "blockquote",
    "br",
    "dd",
    "div",
    "dl",
    "dt",
    "figcaption",
    "figure",
    "footer",
    "form",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hr",
    "li",
    "main",
    "nav",
    "ol",
    "option",
    "p",
    "pre",
    "section",
    "table",
    "td",
    "th",
    "tr",
    "ul",
];

/// Visible text of an HTML document: scripts, styles and comments dropped, block tags turned into
/// spaces, entities decoded, whitespace collapsed.
pub fn visible_text(html: &str) -> String {
    // ASCII lowercasing keeps byte offsets identical, so offsets found in `lower` slice `html`.
    let lower = html.to_ascii_lowercase();
    let mut out = String::new();
    let mut pos = 0;
    while pos < html.len() {
        let Some(rel) = lower[pos..].find('<') else {
            push_decoded(&mut out, &html[pos..]);
            break;
        };
        let lt = pos + rel;
        push_decoded(&mut out, &html[pos..lt]);
        // A `<` that does not begin a tag or comment (as in `5 < 6`) is text.
        let starts_markup = lower[lt + 1..]
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '/' || c == '!');
        if !starts_markup {
            out.push('<');
            pos = lt + 1;
            continue;
        }
        if lower[lt..].starts_with("<!--") {
            pos = lower[lt..]
                .find("-->")
                .map_or(html.len(), |end| lt + end + 3);
            continue;
        }
        let gt = lower[lt..].find('>').map_or(html.len(), |end| lt + end + 1);
        let (name, closing) = tag_name(&lower[lt + 1..gt]);
        if !closing && RAW_TEXT_TAGS.contains(&name.as_str()) {
            // Skip to the matching close tag; the loop then consumes that tag like any other.
            let close = format!("</{name}");
            pos = lower[gt..].find(&close).map_or(html.len(), |end| gt + end);
            out.push(' ');
            continue;
        }
        if BLOCK_TAGS.contains(&name.as_str()) {
            out.push(' ');
        }
        pos = gt;
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The document title, decoded and collapsed; `None` when absent or blank.
pub fn extract_title(html: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let start = lower.find("<title")?;
    let open_end = start + lower[start..].find('>')? + 1;
    let close = open_end + lower[open_end..].find("</title")?;
    let mut title = String::new();
    push_decoded(&mut title, &html[open_end..close]);
    let collapsed = title.split_whitespace().collect::<Vec<_>>().join(" ");
    (!collapsed.is_empty()).then_some(collapsed)
}

/// Name of an open or close tag (lowercase, without the slash) and whether it closes.
fn tag_name(inside: &str) -> (String, bool) {
    let closing = inside.starts_with('/');
    let name: String = inside
        .trim_start_matches('/')
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric())
        .collect();
    (name, closing)
}

fn push_decoded(out: &mut String, raw: &str) {
    let mut rest = raw;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp..];
        // Only the next few bytes can hold an entity; scanning further would make many bare `&`
        // quadratic on a large page. The byte is ASCII, so the slice stays on a char boundary.
        match after.bytes().take(11).position(|byte| byte == b';') {
            Some(end) => match decode_entity(&after[1..end]) {
                Some(decoded) => {
                    out.push(decoded);
                    rest = &after[end + 1..];
                }
                None => {
                    out.push('&');
                    rest = &after[1..];
                }
            },
            None => {
                out.push('&');
                rest = &after[1..];
            }
        }
    }
    out.push_str(rest);
}

fn decode_entity(name: &str) -> Option<char> {
    match name {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" | "#39" => Some('\''),
        "nbsp" => Some(' '),
        _ => {
            let number = if let Some(hex) = name.strip_prefix("#x").or(name.strip_prefix("#X")) {
                u32::from_str_radix(hex, 16).ok()?
            } else {
                name.strip_prefix('#')?.parse().ok()?
            };
            char::from_u32(number)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visible_text_drops_scripts_styles_and_comments() {
        let html = "<html><head><title>T</title><style>p{color:red}</style></head>\
            <body><!-- hidden --><script>var x = '<p>no</p>';</script>\
            <h1>Hello</h1><p>World &amp; friends</p><noscript>enable js</noscript></body></html>";
        assert_eq!(visible_text(html), "Hello World & friends");
    }

    #[test]
    fn block_tags_separate_words_and_entities_decode() {
        assert_eq!(
            visible_text("<li>one</li><li>two&nbsp;&#x41;&#66;</li>"),
            "one two AB"
        );
        assert_eq!(visible_text("a<br>b"), "a b");
        assert_eq!(
            visible_text("fish &chips; &unknown; 5 & 6"),
            "fish &chips; &unknown; 5 & 6"
        );
    }

    #[test]
    fn unterminated_script_does_not_panic_or_leak() {
        assert_eq!(visible_text("before<script>never closed"), "before");
        assert_eq!(visible_text("tail <"), "tail <");
    }

    #[test]
    fn title_is_decoded_and_optional() {
        assert_eq!(
            extract_title("<title>  Fluid &amp;\n Agent </title>"),
            Some("Fluid & Agent".into())
        );
        assert_eq!(extract_title("<title>   </title>"), None);
        assert_eq!(extract_title("<p>no title</p>"), None);
    }

    #[test]
    fn lone_angle_bracket_stays_text() {
        assert_eq!(visible_text("5 < 6 and 7 > 2"), "5 < 6 and 7 > 2");
    }
}
