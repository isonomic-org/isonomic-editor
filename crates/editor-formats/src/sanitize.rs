// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The allow-list markup from elsewhere passes before the editor writes
//! it as HTML: a fixed set of tags with no attributes, links of the
//! allowed schemes, and on table cells and columns only the `scope`
//! and styles the table writer itself makes; text escaped. Anything
//! else is left out: other tags, every other attribute (so no event
//! handler and no other style), comments and declarations, and what
//! scripts and styles hold.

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
    "colgroup",
    "col",
    "thead",
    "tbody",
    "tr",
    "th",
    "td",
    "sub",
    "sup",
    "small",
    "time",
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

/// The end of the tag that starts at `from` (just after its `<`): the
/// index of its `>`, quotes respected. `None` when it never ends.
pub(crate) fn tag_end(source: &str, from: usize) -> Option<usize> {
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

/// The value of attribute `name` in a tag's inside (`a href="x"`),
/// read in one pass over its attributes in order, so the name inside
/// another attribute's value is never taken for it.
pub(crate) fn attribute<'a>(inside: &'a str, name: &str) -> Option<&'a str> {
    let bytes = inside.as_bytes();
    let space = |b: u8| b.is_ascii_whitespace() || b == b'/';
    // Past the tag's name.
    let mut at = bytes.iter().position(|b| space(*b)).unwrap_or(bytes.len());
    loop {
        while at < bytes.len() && space(bytes[at]) {
            at += 1;
        }
        if at >= bytes.len() {
            return None;
        }
        let start = at;
        while at < bytes.len() && !space(bytes[at]) && bytes[at] != b'=' {
            at += 1;
        }
        let key = &inside[start..at];
        while at < bytes.len() && bytes[at].is_ascii_whitespace() {
            at += 1;
        }
        let mut value = "";
        if at < bytes.len() && bytes[at] == b'=' {
            at += 1;
            while at < bytes.len() && bytes[at].is_ascii_whitespace() {
                at += 1;
            }
            match bytes.get(at) {
                Some(&quote @ (b'"' | b'\'')) => {
                    let end =
                        inside[at + 1..].find(quote as char).map_or(bytes.len(), |e| at + 1 + e);
                    value = &inside[at + 1..end];
                    at = (end + 1).min(bytes.len());
                }
                _ => {
                    let end = inside[at..]
                        .find(|c: char| c.is_ascii_whitespace())
                        .map_or(bytes.len(), |e| at + e);
                    value = &inside[at..end];
                    at = end;
                }
            }
        }
        if key.eq_ignore_ascii_case(name) {
            return Some(value);
        }
    }
}

/// `markup` held to the allow-list. Total and linear: any input gives
/// output that opens no script, carries no attribute but a safe `href`,
/// leaves no `<` unescaped outside the tags it writes, and is balanced:
/// it closes only tags it opened and closes all of them at its end, so
/// it can neither close nor wrap the markup around it.
pub fn sanitize_html(markup: &str) -> String {
    let mut out = String::with_capacity(markup.len());
    let mut open: Vec<String> = Vec::new();
    // How many of each name are open, so a closer or a link never
    // searches the stack in vain: every entry searched is also closed.
    let mut counts: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut at = 0;
    // A tag whose content is being left out, until it closes.
    let mut skipping: Option<String> = None;
    while at < markup.len() {
        let Some(lt) = markup[at..].find('<').map(|found| at + found) else {
            if skipping.is_none() {
                escape_text(&markup[at..], &mut out);
            }
            break;
        };
        if skipping.is_none() {
            escape_text(&markup[at..lt], &mut out);
        }
        let starts_tag = markup[lt + 1..]
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || matches!(c, '/' | '!' | '?'));
        if !starts_tag {
            // A `<` before anything else is text.
            if skipping.is_none() {
                out.push_str("&lt;");
            }
            at = lt + 1;
            continue;
        }
        if markup[lt..].starts_with("<!--") {
            // A comment, to its end or to the end of the input; `<!-->`
            // and `<!--->` end at once.
            let body = lt + 4;
            at = if markup[body..].starts_with('>') {
                body + 1
            } else if markup[body..].starts_with("->") {
                body + 2
            } else {
                markup[body..].find("-->").map_or(markup.len(), |end| body + end + 3)
            };
            continue;
        }
        let Some(end) = tag_end(markup, lt + 1) else {
            // A `<` that opens no tag is text.
            if skipping.is_none() {
                escape_text(&markup[lt..], &mut out);
            }
            break;
        };
        let inside = &markup[lt + 1..end];
        at = end + 1;
        if inside.starts_with('!') || inside.starts_with('?') {
            continue;
        }
        let closing = inside.starts_with('/');
        // The name runs to whitespace, `/` or the end; a name with
        // anything but ASCII letters and digits is no tag kept.
        let name: String = inside
            .trim_start_matches('/')
            .split(|c: char| c.is_ascii_whitespace() || c == '/')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        let name =
            if name.chars().all(|c| c.is_ascii_alphanumeric()) { name } else { String::new() };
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
        if name != "a" && !KEPT.contains(&name.as_str()) {
            continue;
        }
        if closing {
            // Closes only a tag opened here, and what was opened in it.
            if counts.get(&name).copied().unwrap_or(0) > 0
                && let Some(depth) = open.iter().rposition(|tag| *tag == name)
            {
                for tag in open.drain(depth..).rev() {
                    out.push_str(&format!("</{tag}>"));
                    if let Some(count) = counts.get_mut(&tag) {
                        *count = count.saturating_sub(1);
                    }
                }
            }
            continue;
        }
        if VOID.contains(&name.as_str()) {
            out.push_str(&format!("<{name}{}>", table_attributes(&name, inside)));
            continue;
        }
        if name == "a" {
            if counts.get("a").copied().unwrap_or(0) > 0 {
                continue;
            }
            out.push_str("<a");
            let href = attribute(inside, "href").filter(|href| !href.chars().any(char::is_control));
            if let Some(href) = href.filter(|href| safe_link(href)) {
                out.push_str(" href=\"");
                escape_text(href, &mut out);
                out.push('"');
            }
            out.push('>');
        } else {
            out.push_str(&format!("<{name}{}>", table_attributes(&name, inside)));
        }
        *counts.entry(name.clone()).or_insert(0) += 1;
        open.push(name);
    }
    for tag in open.into_iter().rev() {
        out.push_str(&format!("</{tag}>"));
    }
    out
}

/// Kept tags that have no content and are never closed.
const VOID: &[&str] = &["br", "hr", "col"];

/// The attributes a table cell or column keeps: `scope` on a header
/// cell, `text-align` on a cell and `width` on a column, each only as
/// the table writer formats it; and a date's `datetime`.
fn table_attributes(name: &str, inside: &str) -> String {
    let mut out = String::new();
    // A date's `datetime`, only as a date the writer would write.
    if name == "time"
        && let Some(date) = attribute(inside, "datetime").and_then(editor_model::Date::parse)
    {
        return format!(" datetime=\"{}\"", date.iso());
    }
    let style = attribute(inside, "style").unwrap_or("");
    if name == "th"
        && let Some(scope) =
            attribute(inside, "scope").filter(|scope| ["col", "row"].contains(scope))
    {
        out.push_str(&format!(" scope=\"{scope}\""));
    }
    let kept = match name {
        "th" | "td" => {
            let align = style.strip_prefix("text-align: ");
            align.filter(|align| ["left", "center", "right"].contains(align)).is_some()
        }
        // Only as the writer formats it: not `12.rem` nor `012rem`.
        "col" => {
            style.strip_prefix("width: ").and_then(|w| w.strip_suffix("rem")).is_some_and(|width| {
                width.len() <= 24
                    && width.bytes().all(|b| b.is_ascii_digit() || b == b'.')
                    && width.parse::<f64>().is_ok_and(|parsed| {
                        editor_model::width_fits(parsed)
                            && crate::html_table::width_style(parsed) == style
                    })
            })
        }
        _ => false,
    };
    if kept {
        out.push_str(&format!(" style=\"{style}\""));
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
