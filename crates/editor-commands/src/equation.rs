// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Inline equations: made from selected text or at the caret, and their
//! source changed in place.

use editor_model::{
    ATOM_CHAR, Content, ContentKind, Document, InlineText, Intent, MOST_TEX_BYTES, Position,
    Selection, Transaction, equation_atom, equation_of,
};

use crate::build::{ordered, replace_op};

/// Turns the selected text into an inline equation whose source is that
/// text, or puts an empty equation at the caret, as one undo step. The
/// caret goes after it. `None` outside rich text, in code, across
/// blocks, or for a source over [`MOST_TEX_BYTES`].
pub fn inline_equation(doc: &Document, selection: &Selection) -> Option<Transaction> {
    let (start, end) = match selection {
        Selection::Text { .. } => ordered(doc, selection)?,
        _ => return None,
    };
    if start.block != end.block {
        return None;
    }
    let block = doc.get(start.block)?;
    let registry = doc.registry();
    if !registry.is_known(&block.kind) || registry.content(&block.kind) != ContentKind::Inline {
        return None;
    }
    let Content::Inline(text) = &block.content else { return None };
    if text.marks_at(start.offset).code && start.offset == end.offset {
        return None;
    }
    let source: String =
        text.text().get(start.offset..end.offset)?.chars().filter(|ch| *ch != ATOM_CHAR).collect();
    if source.len() > MOST_TEX_BYTES || source.contains('\n') {
        return None;
    }
    let mut marks = text.marks_at(start.offset);
    marks.code = false;
    let with = InlineText::atom(equation_atom(source.trim()), marks);
    let after = start.offset + with.len();
    let op = replace_op(doc, start.block, start.offset..end.offset, with)?;
    let tx = Transaction::new(Intent::Command).select(Selection::caret(start.block, after));
    Some(tx.op(op))
}

/// The source of the inline equation at `at`; `None` when no equation
/// starts there.
pub fn equation_at(doc: &Document, at: Position) -> Option<String> {
    let Content::Inline(text) = &doc.get(at.block)?.content else { return None };
    text.spans()
        .find(|(range, _)| range.start == at.offset)
        .and_then(|(_, run)| equation_of(run.atom.as_ref()?).map(str::to_owned))
}

/// Gives the inline equation at `at` the source `tex`, as one undo step;
/// an empty source removes it. `None` when no equation starts there,
/// the source is unchanged, over [`MOST_TEX_BYTES`] or holds a line
/// break.
pub fn set_equation(doc: &Document, at: Position, tex: &str) -> Option<Transaction> {
    let old = equation_at(doc, at)?;
    let tex = tex.trim();
    if (old == tex && !tex.is_empty()) || tex.len() > MOST_TEX_BYTES || tex.contains('\n') {
        return None;
    }
    let Content::Inline(text) = &doc.get(at.block)?.content else { return None };
    let marks = text.marks_at(at.offset);
    let range = at.offset..at.offset + ATOM_CHAR.len_utf8();
    let with = match tex.is_empty() {
        true => InlineText::new(),
        false => InlineText::atom(equation_atom(tex), marks),
    };
    let op = replace_op(doc, at.block, range, with)?;
    Some(Transaction::new(Intent::Command).op(op))
}

/// The inline equation the selection is on: the one it covers exactly,
/// or one just before or after a caret. Where it starts.
fn equation_under(doc: &Document, selection: &Selection) -> Option<Position> {
    let (start, end) = ordered(doc, selection)?;
    if start.block != end.block {
        return None;
    }
    let width = ATOM_CHAR.len_utf8();
    let mut candidates = vec![start.offset];
    if start.offset == end.offset {
        candidates.extend(start.offset.checked_sub(width));
    } else if end.offset - start.offset != width {
        return None;
    }
    candidates
        .into_iter()
        .map(|offset| Position::new(start.block, offset))
        .find(|at| equation_at(doc, *at).is_some())
}

/// What the equation key does: on an inline equation (selected, or
/// beside the caret), puts its source back as text, selected, to be
/// edited and turned back; anywhere else, [`inline_equation`]. One undo
/// step.
pub fn toggle_inline_equation(doc: &Document, selection: &Selection) -> Option<Transaction> {
    let Some(at) = equation_under(doc, selection) else {
        return inline_equation(doc, selection);
    };
    let tex = equation_at(doc, at)?;
    let Content::Inline(text) = &doc.get(at.block)?.content else { return None };
    let marks = text.marks_at(at.offset);
    let range = at.offset..at.offset + ATOM_CHAR.len_utf8();
    let op = replace_op(doc, at.block, range, InlineText::styled(&tex, marks))?;
    let head = Position::new(at.block, at.offset + tex.len());
    let tx = Transaction::new(Intent::Command).select(Selection::Text { anchor: at, head });
    Some(tx.op(op))
}
