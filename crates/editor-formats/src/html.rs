// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use editor_model::{Block, Content, Document, InlineText, PropValue, kinds};

use crate::FormSet;
use crate::forms::Form;
use crate::json::prop_text;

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

/// Block text, escaped, with each line break written as `<br>`, since
/// a browser shows a bare newline in text as a space.
pub(crate) fn escape_text(text: &str, out: &mut String) {
    for (index, line) in text.split('\n').enumerate() {
        if index > 0 {
            out.push_str("<br>");
        }
        escape(line, out);
    }
}

/// Links are written only for schemes that are safe to follow. A
/// scheme is matched in any case, as browsers match it.
use crate::sanitize::safe_link;

pub(crate) fn inline(text: &InlineText, out: &mut String) {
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
            Some(atom) if let Some(date) = crate::dates::html_atom(atom) => out.push_str(&date),
            Some(atom) if let Some(tex) = editor_model::equation_of(atom) => {
                out.push_str("<span data-equation>\\(");
                escape_text(tex, out);
                out.push_str("\\)</span>");
            }
            Some(atom) => {
                let label =
                    atom.attrs.get("label").map(prop_text).unwrap_or_else(|| atom.kind.clone());
                escape(&format!("@{label}"), out);
            }
            None => escape_text(&text.text()[span], out),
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

fn blocks(doc: &Document, ids: &[editor_model::BlockId], forms: &FormSet, out: &mut String) {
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
                // Clamped as the Markdown writer clamps it.
                match block.props.get("level").and_then(PropValue::as_int).unwrap_or(1) {
                    ..=1 => "h1",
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
            kinds::EQUATION => {
                out.push_str("<div data-block-type=\"equation\">\\[");
                escape_text(block.content.text(), out);
                out.push_str("\\]</div>\n");
                blocks(doc, &block.children, forms, out);
                continue;
            }
            kinds::BUTTON => {
                crate::button::html(doc, block.id, out);
                continue;
            }
            kinds::EMBED => {
                crate::embed::html(doc, block, out);
                continue;
            }
            _ if let Content::Table(table) = &block.content => {
                crate::html_table::table_html(block, table, out);
                blocks(doc, &block.children, forms, out);
                continue;
            }
            kinds::COLUMN_LIST | kinds::COLUMN => {
                crate::html_columns::columns(doc, block, out);
                blocks(doc, &block.children, forms, out);
                out.push_str("</div>\n");
                continue;
            }
            _ if block.kind.as_str().contains('.') => {
                custom(doc, block, forms, out);
                continue;
            }
            _ if list.is_some() => "li",
            _ => "p",
        };
        // Only list items and quotes may hold blocks. Any other block
        // with children is written as its own element followed by its
        // children, both inside a `div`, so no block sits inside a `p`,
        // a heading or a `pre`.
        let wrap = !block.children.is_empty() && !matches!(tag, "li" | "blockquote");
        if wrap {
            out.push_str("<div>");
        }
        out.push_str(&format!("<{tag}>"));
        if block.kind.is(kinds::TODO) {
            let checked = block.props.get("checked").and_then(PropValue::as_bool).unwrap_or(false);
            out.push_str("<input type=\"checkbox\" disabled");
            out.push_str(if checked { " checked> " } else { "> " });
        }
        match &block.content {
            Content::Inline(text) => inline(text, out),
            Content::Plain(text) => {
                out.push_str("<code>");
                escape(text, out);
                out.push_str("</code>");
            }
            // No text of its own; a table's cells are not written here.
            Content::None | Content::Table(_) => {}
            _ => {}
        }
        if wrap {
            out.push_str(&format!("</{tag}>\n"));
            blocks(doc, &block.children, forms, out);
            out.push_str("</div>\n");
        } else {
            if !block.children.is_empty() {
                out.push('\n');
                blocks(doc, &block.children, forms, out);
            }
            out.push_str(&format!("</{tag}>\n"));
        }
    }
    if let Some(tag) = open {
        out.push_str(&format!("</{tag}>\n"));
    }
}

/// HTML for publishing and the clipboard. Text is escaped and links
/// are limited to safe schemes.
/// A block of an app's type: its form, held to the allow-list, or a
/// `div` naming its type around its text; its children after it.
fn custom(doc: &Document, block: &Block, forms: &FormSet, out: &mut String) {
    match forms.give(doc, block.id, Form::Html) {
        Some(markup) => {
            out.push_str(&crate::sanitize_html(&markup));
            out.push('\n');
        }
        None => {
            out.push_str("<div data-block-type=\"");
            escape(block.kind.as_str(), out);
            out.push_str("\">");
            if let Content::Inline(text) = &block.content {
                inline(text, out);
            } else if let Content::Plain(text) = &block.content {
                escape_text(text, out);
            }
            out.push_str("</div>\n");
        }
    }
    blocks(doc, &block.children, forms, out);
}

pub fn to_html(doc: &Document) -> String {
    to_html_with(doc, &FormSet::default())
}

/// HTML for the document, an app's blocks through their type's form in
/// `forms` where it has one.
pub fn to_html_with(doc: &Document, forms: &FormSet) -> String {
    // Synced blocks read as what they show.
    let doc = &*crate::expand_synced(doc, &|_| None);
    let mut out = String::new();
    blocks(doc, doc.root(), forms, &mut out);
    out
}
