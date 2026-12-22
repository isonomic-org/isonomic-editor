// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! How an embed is written where it is not drawn: its title, then its
//! fallback text. The app's reference is written by the lossless forms
//! only, since it means nothing outside the app.

use editor_model::{Block, BlockId, Document, Embed, InlineText, Mark, Marks};

/// The title and the fallback text of an embed; the engine's name for
/// one with neither.
fn parts(doc: &Document, id: BlockId) -> Option<(String, String)> {
    let embed = Embed::of(doc.block_ref(id)?)?;
    let fallback = embed.fallback.trim_end().replace(['\r', editor_model::ATOM_CHAR], "");
    let title = match embed.title.trim().is_empty() && !fallback.trim().is_empty() {
        true => String::new(),
        false => embed.name().trim().replace(['\n', '\r', editor_model::ATOM_CHAR], " "),
    };
    Some((title, fallback))
}

pub(crate) fn plain(doc: &Document, id: BlockId, indent: &str, out: &mut String) {
    let Some((title, fallback)) = parts(doc, id) else { return };
    for line in
        [title.as_str()].into_iter().filter(|title| !title.is_empty()).chain(fallback.lines())
    {
        out.push_str(indent);
        out.push_str(line);
        out.push('\n');
    }
}

pub(crate) fn html(doc: &Document, block: &Block, out: &mut String) {
    let Some((title, fallback)) = parts(doc, block.id) else { return };
    out.push_str("<div data-block-type=\"embed\">");
    if !title.is_empty() {
        out.push_str("<p><strong>");
        crate::html::escape_text(&title, out);
        out.push_str("</strong></p>");
    }
    if !fallback.trim().is_empty() {
        out.push_str("<p>");
        crate::html::escape_text(&fallback, out);
        out.push_str("</p>");
    }
    out.push_str("</div>\n");
}

/// The title in bold, then the fallback as a paragraph per stretch of
/// lines, indented by `pad`. For people; not read back as an embed.
pub(crate) fn markdown(doc: &Document, block: &Block, pad: &str, out: &mut String) {
    let Some((title, fallback)) = parts(doc, block.id) else { return };
    let mut paragraph = |text: InlineText| {
        let line = crate::markdown::paragraph_line(&crate::markdown::inline(&text));
        out.push_str(&format!("{pad}{line}\n\n"));
    };
    if !title.is_empty() {
        paragraph(InlineText::styled(&title, Marks::default().with(Mark::Bold)));
    }
    for part in fallback.split("\n\n").map(|part| part.trim_matches('\n')) {
        if !part.trim().is_empty() {
            paragraph(InlineText::plain(part));
        }
    }
}
