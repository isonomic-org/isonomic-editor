// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Turning model blocks into the component library's block nodes.

use editor_model::{Block, Content, Document, InlineText, PropValue, kinds};
use ui::SharedString;
use ui::base::LayoutDirection;
use ui::base::text::MarkdownNode;
use ui::base::text::editor_host::{
    BlockNode, CodeBlock, InlineNode, LinkMark, Paragraph, ParagraphAlign, Span, TextMark,
};

use crate::colors::Highlights;
use crate::direction::{draws_marker, layout_direction};
use crate::labels::Labels;

/// What an empty paragraph says while the caret is in it. Not part of
/// the document.
pub const PLACEHOLDER: &str = "Type / to insert a block";

/// What an empty block of text says while the caret is in it, by its
/// type: the paragraph's invitation, or the name of what it is. Code,
/// which draws its own leaf, and blocks without text say nothing.
pub fn hint_for(block: &Block) -> Option<&'static str> {
    let level = int(block, "level").unwrap_or(0);
    Some(match block.kind.as_str() {
        kinds::PARAGRAPH => PLACEHOLDER,
        kinds::HEADING => match level {
            2 => "Heading 2",
            3 => "Heading 3",
            _ => "Heading 1",
        },
        kinds::BULLETED | kinds::NUMBERED => "List",
        kinds::TODO => "To-do",
        kinds::QUOTE => "Quote",
        kinds::CALLOUT => "Callout",
        kinds::TOGGLE if (1..=3).contains(&level) => "Toggle heading",
        kinds::TOGGLE => "Toggle",
        _ => return None,
    })
}

/// How a block's text sits in its width, from its
/// [`editor_blocks::ALIGN_TUNE`]: `None` for the start edge, which is
/// also what a name the view does not know gives.
pub fn align_of(block: &Block) -> Option<ParagraphAlign> {
    let name = block.tunes.get(editor_blocks::ALIGN_TUNE)?.as_text()?;
    match name {
        "center" => Some(ParagraphAlign::Center),
        "end" => Some(ParagraphAlign::End),
        "justify" => Some(ParagraphAlign::Justify),
        _ => None,
    }
}

/// A block's text as a leaf, keyed `key`, set in the width as `align`
/// from the edge `direction` starts at (the interface's when `None`), its
/// mentions drawn with the current labels in `labels`.
pub(crate) fn paragraph(
    text: &InlineText,
    key: u64,
    highlight: Highlights,
    hint: Option<&str>,
    align: Option<ParagraphAlign>,
    direction: Option<LayoutDirection>,
    labels: &Labels,
) -> Paragraph {
    let mut out = Paragraph::default();
    if let Some(direction) = direction {
        out = out.with_direction(direction);
    }
    if let Some(align) = align {
        out = out.with_align(align);
    }
    if text.is_empty() {
        // An empty keyed leaf still reports one line, so the caret has a
        // place without any stand-in text.
        if let Some(hint) = hint {
            out.push(InlineNode::new(hint.to_owned()));
        }
        return out.with_leaf_key(key);
    }
    // Text between atoms is one run with its marks; an atom is drawn
    // as its label, standing for its one placeholder character.
    let mut start = 0;
    let mut marks = Vec::new();
    for (range, run) in text.spans() {
        let Some(atom) = &run.atom else {
            if !run.marks.is_plain() {
                marks.push((range.start - start..range.end - start, mark(&run.marks, highlight)));
            }
            continue;
        };
        let before = text.text().get(start..range.start).unwrap_or_default();
        if !before.is_empty() {
            out.push(InlineNode::new(before.to_owned()).marks(std::mem::take(&mut marks)));
        }
        marks.clear();
        let shown = MarkdownNode::new("atom", ()).text(atom_shown(atom, labels));
        let len = shown.as_text().len();
        let marked = (!run.marks.is_plain()).then(|| (0..len, mark(&run.marks, highlight)));
        out.push(InlineNode::custom(shown).marks(marked.into_iter().collect()));
        start = range.end;
    }
    let rest = text.text().get(start..).unwrap_or_default();
    if !rest.is_empty() || start == 0 {
        out.push(InlineNode::new(rest.to_owned()).marks(marks));
    }
    out.with_leaf_key(key)
}

/// How a run's marks are drawn.
fn mark(marks: &editor_model::Marks, highlight: Highlights) -> TextMark {
    TextMark {
        bold: marks.bold,
        italic: marks.italic,
        strikethrough: marks.strike,
        underline: marks.underline,
        code: marks.code,
        highlight: marks.highlight.as_deref().map(|name| highlight.of(name)),
        link: marks.link.as_ref().map(|url| LinkMark {
            url: SharedString::from(url.clone()),
            identifier: None,
            title: None,
        }),
    }
}

/// What an inline atom shows: a mention's saved label after `@`, or
/// the atom's kind.
pub fn atom_label(atom: &editor_model::Atom) -> String {
    atom_shown(atom, &Labels::default())
}

/// What an empty inline equation shows.
pub(crate) const EMPTY_EQUATION: &str = "equation";

/// What an inline atom is drawn as: a date in its readable form; an
/// equation set as text; a
/// mention's current label from `labels` when the host gave one, else
/// its saved label, after `@`; or the atom's kind.
pub(crate) fn atom_shown(atom: &editor_model::Atom, labels: &Labels) -> String {
    // A date is drawn from its date, readable, with no `@`.
    if let Some(date) = editor_model::date_of(atom) {
        return date.readable();
    }
    // An equation is drawn set as text; an empty one says what it is.
    if let Some(tex) = editor_model::equation_of(atom) {
        let set = editor_formats::typeset_tex(tex);
        return if set.is_empty() { EMPTY_EQUATION.to_owned() } else { set };
    }
    let Some((kind, id, saved)) = editor_commands::mention_of(atom) else {
        return atom.kind.clone();
    };
    let key = (kind.to_owned(), id.to_owned());
    match labels.live(&key) {
        // A live label was cut to the limit when it came.
        Some(live) => format!("@{live}"),
        // A label from elsewhere may be longer than one chosen here.
        None if !saved.is_empty() => {
            format!("@{}", editor_commands::cut_to(saved, editor_commands::MOST_LABEL_BYTES))
        }
        None => atom.kind.clone(),
    }
}

fn int(block: &Block, key: &str) -> Option<i64> {
    block.props.get(key).and_then(PropValue::as_int)
}

/// The node that draws one block. `number` is the block's place in a
/// run of numbered items; `hint` is what to show if it is empty; `rtl`
/// whether it starts at the right.
#[allow(clippy::too_many_arguments)]
pub fn node_for(
    doc: &Document,
    block: &Block,
    key: u64,
    number: u32,
    highlight: Highlights,
    hint: Option<&str>,
    rtl: bool,
    labels: &Labels,
) -> BlockNode {
    let text = match &block.content {
        Content::Inline(text) => text.clone(),
        Content::Plain(text) => InlineText::plain(text),
        _ => InlineText::new(),
    };
    let align = if crate::block_tunes::aligns(block) { align_of(block) } else { None };
    let reads = Some(layout_direction(rtl));
    let leaf =
        || BlockNode::Paragraph(paragraph(&text, key, highlight, hint, align, reads, labels));
    let item = |ordered: bool, checked: Option<bool>| BlockNode::List {
        children: vec![BlockNode::ListItem {
            children: vec![leaf()],
            spread: false,
            checked,
            task_marker: None,
            span: None,
        }],
        ordered,
        start: ordered.then_some(number),
        span: None,
    };
    // A table is drawn by the view as rows of cells, each cell a leaf of
    // its own, and a table block read as unknown as an unknown block:
    // neither has a text leaf here.
    let table = doc.registry().content(&block.kind) == editor_model::ContentKind::Table;
    if !doc.registry().is_known(&block.kind) || table {
        // Drawn by the view as the unknown block, with no text leaf.
        return BlockNode::Paragraph(Paragraph::default());
    }
    match block.kind.as_str() {
        // The view draws the marker, at the right.
        _ if draws_marker(block, rtl) => leaf(),
        kinds::HEADING => BlockNode::Heading {
            level: int(block, "level").unwrap_or(1).clamp(1, 3) as u8,
            children: paragraph(&text, key, highlight, hint, align, reads, labels),
            span: None,
        },
        kinds::BULLETED => item(false, None),
        kinds::NUMBERED => item(true, None),
        kinds::TODO => {
            let checked = block.props.get("checked").and_then(PropValue::as_bool).unwrap_or(false);
            item(false, Some(checked))
        }
        kinds::TOGGLE => match int(block, "level").unwrap_or(0) {
            level @ 1..=3 => BlockNode::Heading {
                level: level as u8,
                children: paragraph(&text, key, highlight, hint, align, reads, labels),
                span: None,
            },
            _ => leaf(),
        },
        // Drawn by the view as a list of headings, with no text leaf.
        kinds::TABLE_OF_CONTENTS
        | kinds::IMAGE
        | kinds::FILE
        | kinds::BOOKMARK
        | kinds::EMBED
        | kinds::BUTTON
        | kinds::SYNCED => BlockNode::Paragraph(Paragraph::default()),
        kinds::QUOTE => BlockNode::Blockquote { children: vec![leaf()], span: None },
        kinds::DIVIDER => BlockNode::HorizontalRule { span: None },
        // The source, edited as code; the view draws the result under it.
        kinds::EQUATION => BlockNode::CodeBlock(
            CodeBlock::new(text.text().to_owned().into(), None, None::<Span>).with_leaf_key(key),
        ),
        kinds::CODE => {
            let language = block.props.get("language").and_then(PropValue::as_text);
            let language =
                language.filter(|name| !name.is_empty()).map(|name| name.to_owned().into());
            let code = text.text().to_owned();
            BlockNode::CodeBlock(
                CodeBlock::new(code.into(), language, None::<Span>).with_leaf_key(key),
            )
        }
        _ => leaf(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use editor_model::SeqIds;

    /// The language each code block of `markdown` hands the component
    /// library, which colors the code by it.
    fn languages(markdown: &str) -> Vec<Option<String>> {
        let registry = editor_blocks::Specs::standard().registry();
        let doc = editor_formats::from_markdown(markdown, registry, &mut SeqIds::new(1));
        let labels = Labels::default();
        doc.root()
            .iter()
            .filter_map(|id| {
                let block = doc.get(*id)?;
                match node_for(&doc, block, 1, 1, Highlights::plain(), None, false, &labels) {
                    BlockNode::CodeBlock(code) => Some(code.lang().map(|lang| lang.to_string())),
                    _ => None,
                }
            })
            .collect()
    }

    #[test]
    fn a_code_block_hands_on_its_language_and_plain_text_none() {
        let read = languages("```rust\nfn main() {}\n```\n\n```\nplain\n```\n\nText\n");
        assert_eq!(read, vec![Some("rust".to_owned()), None]);
    }
}
