// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use editor_model::{Block, Content, Document, InlineText, PropValue, kinds};

fn escape(text: &str, out: &mut String) {
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            editor_model::ATOM_CHAR => {}
            other => out.push(other),
        }
    }
}

/// Links are written only for schemes that are safe to follow.
pub(crate) fn safe_link(url: &str) -> bool {
    ["https://", "http://", "mailto:"].iter().any(|scheme| url.starts_with(scheme))
}

fn inline(text: &InlineText, out: &mut String) {
    for (span, run) in text.spans() {
        let marks = &run.marks;
        let link = marks.link.as_deref().filter(|url| safe_link(url));
        let tags: [(bool, &str); 6] = [
            (marks.bold, "strong"),
            (marks.italic, "em"),
            (marks.underline, "u"),
            (marks.strike, "s"),
            (marks.highlight.is_some(), "mark"),
            (marks.code, "code"),
        ];
        if let Some(url) = link {
            out.push_str("<a href=\"");
            escape(url, out);
            out.push_str("\">");
        }
        for (_, tag) in tags.iter().filter(|(on, _)| *on) {
            out.push_str(&format!("<{tag}>"));
        }
        match &run.atom {
            Some(atom) => escape(&format!("@{}", atom.kind), out),
            None => {
                // A line break inside a block of rich text is a <br>;
                // HTML would read a bare newline as a space.
                for (n, line) in text.text()[span].split('\n').enumerate() {
                    if n > 0 {
                        out.push_str("<br>");
                    }
                    escape(line, out);
                }
            }
        }
        for (_, tag) in tags.iter().rev().filter(|(on, _)| *on) {
            out.push_str(&format!("</{tag}>"));
        }
        if link.is_some() {
            out.push_str("</a>");
        }
    }
}

fn list_tag(block: &Block) -> Option<&'static str> {
    match block.kind.as_str() {
        kinds::BULLETED | kinds::TODO => Some("ul"),
        kinds::NUMBERED => Some("ol"),
        _ => None,
    }
}

fn blocks(doc: &Document, ids: &[editor_model::BlockId], out: &mut String) {
    let mut open: Option<&'static str> = None;
    for block in ids.iter().filter_map(|id| doc.get(*id)) {
        let list = list_tag(block);
        if open != list {
            if let Some(tag) = open {
                out.push_str(&format!("</{tag}>\n"));
            }
            if let Some(tag) = list {
                out.push_str(&format!("<{tag}>\n"));
            }
            open = list;
        }
        let tag = match block.kind.as_str() {
            kinds::HEADING => {
                match block.props.get("level").and_then(PropValue::as_int).unwrap_or(1) {
                    1 => "h1",
                    2 => "h2",
                    _ => "h3",
                }
            }
            kinds::QUOTE => "blockquote",
            kinds::DIVIDER => {
                out.push_str("<hr>\n");
                continue;
            }
            kinds::CODE => "pre",
            _ if list.is_some() => "li",
            kinds::CALLOUT => "aside",
            kinds::TOGGLE => "details",
            kinds::TABLE_OF_CONTENTS => continue,
            kinds::IMAGE | kinds::FILE | kinds::BOOKMARK => {
                media(block, out);
                continue;
            }
            // A block HTML has no element for holds its children
            // inside a <div>, as a <p> may not.
            _ if !block.children.is_empty() => "div",
            _ => "p",
        };
        out.push_str(&format!("<{tag}>"));
        if tag == "details" {
            out.push_str("<summary>");
        }
        if block.kind.is(kinds::TODO) {
            let checked = block.props.get("checked").and_then(PropValue::as_bool).unwrap_or(false);
            out.push_str("<input type=\"checkbox\" disabled");
            out.push_str(if checked { " checked> " } else { "> " });
        }
        match &block.content {
            Content::Inline(text) => inline(text, out),
            Content::Plain(text) => {
                let language = block.props.get("language").and_then(PropValue::as_text);
                match language.filter(|language| !language.is_empty()) {
                    Some(language) => {
                        out.push_str("<code class=\"language-");
                        escape(language, out);
                        out.push_str("\">");
                    }
                    None => out.push_str("<code>"),
                }
                escape(text, out);
                out.push_str("</code>");
            }
            Content::None => {}
        }
        if tag == "details" {
            out.push_str("</summary>");
        }
        if !block.children.is_empty() {
            out.push('\n');
            blocks(doc, &block.children, out);
        }
        out.push_str(&format!("</{tag}>\n"));
    }
    if let Some(tag) = open {
        out.push_str(&format!("</{tag}>\n"));
    }
}

fn prop<'a>(block: &'a Block, key: &str) -> &'a str {
    block.props.get(key).and_then(PropValue::as_text).unwrap_or("")
}

/// An image as an <img> and a file or bookmark as a link, where what
/// they point at is a safe address; otherwise only their name.
fn media(block: &Block, out: &mut String) {
    let (src, name) = match block.kind.as_str() {
        kinds::IMAGE => (prop(block, "src"), prop(block, "alt")),
        kinds::FILE => (prop(block, "src"), prop(block, "name")),
        _ => {
            let url = prop(block, "url");
            (url, Some(prop(block, "title")).filter(|t| !t.is_empty()).unwrap_or(url))
        }
    };
    let safe = safe_link(src);
    if block.kind.is(kinds::IMAGE) && safe {
        out.push_str("<img src=\"");
        escape(src, out);
        out.push_str("\" alt=\"");
        escape(name, out);
        out.push_str("\">\n");
        return;
    }
    out.push_str("<p>");
    if safe {
        out.push_str("<a href=\"");
        escape(src, out);
        out.push_str("\">");
    }
    escape(name, out);
    if safe {
        out.push_str("</a>");
    }
    out.push_str("</p>\n");
}

/// HTML for publishing and the clipboard. Text is escaped and links
/// are limited to safe schemes.
pub fn to_html(doc: &Document) -> String {
    let mut out = String::new();
    blocks(doc, doc.root(), &mut out);
    out
}
