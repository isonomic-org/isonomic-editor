// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Turning model blocks into the component library's block nodes.

use editor_model::{Block, Content, Document, InlineText, PropValue, kinds};
use ui::SharedString;
use ui::base::text::editor_host::{
    BlockNode, CodeBlock, InlineNode, LinkMark, Paragraph, ParagraphAlign, Span, TextMark,
};

use crate::colors::Highlights;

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

/// A block's text as a leaf, keyed `key`, set in the width as `align`.
fn paragraph(
    text: &InlineText,
    key: u64,
    highlight: Highlights,
    hint: Option<&str>,
    align: Option<ParagraphAlign>,
) -> Paragraph {
    let mut out = Paragraph::default();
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
    let marks = text
        .spans()
        .filter(|(_, run)| !run.marks.is_plain())
        .map(|(range, run)| {
            let marks = &run.marks;
            let mark = TextMark {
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
            };
            (range, mark)
        })
        .collect();
    out.push(InlineNode::new(text.text().to_owned()).marks(marks));
    out.with_leaf_key(key)
}

fn int(block: &Block, key: &str) -> Option<i64> {
    block.props.get(key).and_then(PropValue::as_int)
}

/// The node that draws one block. `number` is the block's place in a
/// run of numbered items; `hint` is what to show if it is empty.
pub fn node_for(
    doc: &Document,
    block: &Block,
    key: u64,
    number: u32,
    highlight: Highlights,
    hint: Option<&str>,
) -> BlockNode {
    let text = match &block.content {
        Content::Inline(text) => text.clone(),
        Content::Plain(text) => InlineText::plain(text),
        _ => InlineText::new(),
    };
    let align = if crate::block_tunes::aligns(block) { align_of(block) } else { None };
    let leaf = || BlockNode::Paragraph(paragraph(&text, key, highlight, hint, align));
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
    // A table, and a table block read as unknown, is drawn as an
    // unknown block, with no text leaf.
    let table = doc.registry().content(&block.kind) == editor_model::ContentKind::Table;
    if !doc.registry().is_known(&block.kind) || table {
        // Drawn by the view as the unknown block, with no text leaf.
        return BlockNode::Paragraph(Paragraph::default());
    }
    match block.kind.as_str() {
        kinds::HEADING => BlockNode::Heading {
            level: int(block, "level").unwrap_or(1).clamp(1, 3) as u8,
            children: paragraph(&text, key, highlight, hint, align),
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
                children: paragraph(&text, key, highlight, hint, align),
                span: None,
            },
            _ => leaf(),
        },
        // Drawn by the view as a list of headings, with no text leaf.
        kinds::TABLE_OF_CONTENTS | kinds::IMAGE | kinds::FILE => {
            BlockNode::Paragraph(Paragraph::default())
        }
        kinds::QUOTE => BlockNode::Blockquote { children: vec![leaf()], span: None },
        kinds::DIVIDER => BlockNode::HorizontalRule { span: None },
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
