// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The allow-list markup from elsewhere passes before the editor writes
//! it as HTML: a fixed set of tags with no attributes, links of the
//! allowed schemes, text escaped. Anything else is left out: other
//! tags, every other attribute (so no event handler or style), comments
//! and declarations, and what scripts and styles hold.

/// Tags kept, with no attributes.
const KEPT: &[&str] = &[
    "p",
    "div",
    "span",
    "br",
    "hr",
    "strong",
    "b",
    "em",
    "i",
    "u",
    "s",
    "mark",
    "code",
    "pre",
    "blockquote",
    "ul",
    "ol",
    "li",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "table",
    "thead",
    "tbody",
    "tr",
    "th",
    "td",
    "sub",
    "sup",
    "small",
];

/// Tags left out with everything inside them.
const DROPPED_WITH_CONTENT: &[&str] =
    &["script", "style", "iframe", "object", "embed", "template", "noscript", "textarea", "title"];

/// Whether a link may be written: the schemes the editor's own HTML
/// allows.
pub(crate) fn safe_link(url: &str) -> bool {
    ["https://", "http://", "mailto:"].iter().any(|scheme| {
        url.get(..scheme.len()).is_some_and(|start| start.eq_ignore_ascii_case(scheme))
    })
}

fn escape_into(text: &str, out: &mut String) {
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            other => out.push(other),
        }
    }
}

/// The end of the tag that starts at `from` (just after its `<`): the
/// index of its `>`, quotes respected. `None` when it never ends.
fn tag_end(source: &str, from: usize) -> Option<usize> {
    let mut quote: Option<char> = None;
    for (at, ch) in source[from..].char_indices() {
        match (quote, ch) {
            (Some(open), _) if ch == open => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(ch),
            (None, '>') => return Some(from + at),
            _ => {}
        }
    }
    None
}

/// The value of attribute `name` in a tag's inside, unquoted, if any.
fn attribute<'a>(inside: &'a str, name: &str) -> Option<&'a str> {
    let mut rest = inside;
    while let Some(at) = rest.to_ascii_lowercase().find(name) {
        let before = rest[..at].chars().next_back();
        let after = rest[at + name.len()..].trim_start();
        rest = &rest[at + name.len()..];
        if !before.is_some_and(char::is_whitespace) {
            continue;
        }
        let Some(value) = after.strip_prefix('=') else { continue };
        let value = value.trim_start();
        return Some(match value.chars().next() {
            Some(quote @ ('"' | '\'')) => {
                let body = &value[1..];
                &body[..body.find(quote).unwrap_or(body.len())]
            }
            _ => value.split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or(""),
        });
    }
    None
}

/// `markup` held to the allow-list. Total: any input gives output that
/// opens no script, carries no attribute but a safe `href`, and leaves
/// no `<` unescaped outside the tags it writes.
pub fn sanitize_html(markup: &str) -> String {
    let mut out = String::with_capacity(markup.len());
    let mut at = 0;
    // A tag whose content is being left out, until it closes.
    let mut skipping: Option<String> = None;
    while at < markup.len() {
        let Some(open) = markup[at..].find('<').map(|found| at + found) else {
            if skipping.is_none() {
                escape_text(&markup[at..], &mut out);
            }
            break;
        };
        if skipping.is_none() {
            escape_text(&markup[at..open], &mut out);
        }
        let starts_tag = markup[open + 1..]
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || matches!(c, '/' | '!' | '?'));
        if !starts_tag {
            // A `<` before anything else is text.
            if skipping.is_none() {
                out.push_str("&lt;");
            }
            at = open + 1;
            continue;
        }
        if markup[open..].starts_with("<!--") {
            // A comment, to its end or to the end of the input.
            at = markup[open + 4..].find("-->").map_or(markup.len(), |end| open + 4 + end + 3);
            continue;
        }
        let Some(end) = tag_end(markup, open + 1) else {
            // A `<` that opens no tag is text.
            if skipping.is_none() {
                escape_text(&markup[open..], &mut out);
            }
            break;
        };
        let inside = &markup[open + 1..end];
        at = end + 1;
        if inside.starts_with('!') || inside.starts_with('?') {
            continue;
        }
        let closing = inside.starts_with('/');
        let name: String = inside
            .trim_start_matches('/')
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric())
            .collect::<String>()
            .to_ascii_lowercase();
        if let Some(skipped) = &skipping {
            if closing && *skipped == name {
                skipping = None;
            }
            continue;
        }
        if DROPPED_WITH_CONTENT.contains(&name.as_str()) {
            if !closing && !inside.trim_end().ends_with('/') {
                skipping = Some(name);
            }
            continue;
        }
        if name == "a" {
            if closing {
                out.push_str("</a>");
            } else {
                out.push_str("<a");
                if let Some(href) = attribute(inside, "href").filter(|href| safe_link(href)) {
                    out.push_str(" href=\"");
                    escape_into(href, &mut out);
                    out.push('"');
                }
                out.push('>');
            }
            continue;
        }
        if KEPT.contains(&name.as_str()) {
            out.push_str(if closing { "</" } else { "<" });
            out.push_str(&name);
            out.push('>');
        }
    }
    out
}

/// Text between tags, written escaped. An entity it holds, such as
/// `&amp;`, is kept as it is.
fn escape_text(text: &str, out: &mut String) {
    let mut rest = text;
    while let Some(at) = rest.find(['&', '<', '>', '"']) {
        out.push_str(&rest[..at]);
        let ch = rest.as_bytes()[at];
        rest = &rest[at + 1..];
        match ch {
            b'&' if is_entity(rest) => out.push('&'),
            b'&' => out.push_str("&amp;"),
            b'<' => out.push_str("&lt;"),
            b'>' => out.push_str("&gt;"),
            _ => out.push_str("&quot;"),
        }
    }
    out.push_str(rest);
}

/// Whether `rest`, just after an `&`, is an entity: a name or a number
/// and a `;`.
fn is_entity(rest: &str) -> bool {
    let body: String =
        rest.chars().take(32).take_while(|c| c.is_ascii_alphanumeric() || *c == '#').collect();
    !body.is_empty() && rest[body.len()..].starts_with(';')
}
