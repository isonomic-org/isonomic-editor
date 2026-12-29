// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use editor_model::{
    BlockDraft, BlockId, BlockKind, Content, ContentKind, Document, Enter, IdSource, InlineText,
    Intent, Op, PropValue, Props, Selection, Transaction, kinds,
};

use crate::build::{
    Builder, ceil_grapheme, content, delete_range, ordered, replace_op, retype_props, targets,
};

fn done(build: Builder, selection: Selection, intent: Intent) -> Option<Transaction> {
    (!build.ops.is_empty()).then_some(Transaction {
        ops: build.ops,
        selection: Some(selection),
        intent,
    })
}

/// Turns a block into a plain paragraph, dropping its properties.
fn to_paragraph(build: &mut Builder, id: BlockId) -> Option<()> {
    let keys: Vec<String> = build.doc.get(id)?.props.keys().cloned().collect();
    for key in keys {
        build.push(Op::SetProp { id, key, value: None })?;
    }
    build.push(Op::SetKind { id, kind: BlockKind::new(kinds::PARAGRAPH) })
}

fn lift(build: &mut Builder, id: BlockId) -> Option<()> {
    let parent = build.doc.parent(id)?;
    build.move_after(id, parent)
}

/// Backspace at the start of a block. In order: a styled block
/// becomes a paragraph, a nested block lifts one level, and a
/// top-level paragraph joins the block before it.
pub(crate) fn join_backward(doc: &Document, id: BlockId) -> Option<Transaction> {
    let block = doc.get(id).filter(|_| doc.edits_text(id))?;
    let mut build = Builder::new(doc);
    let here = Selection::caret(id, 0);
    if !block.kind.is(kinds::PARAGRAPH) {
        let inline = doc.registry().content(&block.kind) == ContentKind::Inline;
        if !inline && !block.content.is_empty() {
            return None;
        }
        to_paragraph(&mut build, id)?;
        return done(build, here, Intent::Delete);
    }
    if doc.parent(id).is_some() {
        lift(&mut build, id)?;
        return done(build, here, Intent::Delete);
    }
    let prev = doc.prev_in_order(id)?;
    // A table before the caret is selected as a block, never removed.
    if doc.get(prev).is_some_and(|block| block.content.table().is_some()) {
        let selection = Some(Selection::Blocks(vec![prev]));
        return Some(Transaction { ops: Vec::new(), selection, intent: Intent::Command });
    }
    let before = content(doc, prev)?;
    if !before.has_text() {
        build.push(Op::RemoveBlock { id: prev })?;
        return done(build, here, Intent::Delete);
    }
    let at = before.len();
    build.push(Op::ReplaceText { id: prev, range: at..at, with: block.content.to_inline() })?;
    build.lift_children(id)?;
    build.push(Op::RemoveBlock { id })?;
    done(build, Selection::caret(prev, at), Intent::Delete)
}

/// Delete at the end of a block: the next block joins onto it.
pub(crate) fn join_forward(doc: &Document, id: BlockId) -> Option<Transaction> {
    let next = doc.next_in_order(id).filter(|_| doc.edits_text(id))?;
    // A table after the caret is selected as a block, never removed.
    if doc.get(next).is_some_and(|block| block.content.table().is_some()) {
        let selection = Some(Selection::Blocks(vec![next]));
        return Some(Transaction { ops: Vec::new(), selection, intent: Intent::Command });
    }
    let at = content(doc, id)?.len();
    let after = content(doc, next)?;
    let mut build = Builder::new(doc);
    if after.has_text() {
        build.push(Op::ReplaceText { id, range: at..at, with: after.to_inline() })?;
    }
    // What is nested in a block without text outlives it.
    build.lift_children(next)?;
    build.push(Op::RemoveBlock { id: next })?;
    done(build, Selection::caret(id, at), Intent::Delete)
}

/// Enter. Splits the block at the caret; in an empty styled or nested
/// block it leaves the container instead. In a cell it goes to the
/// cell below, and with cells selected to the end of the head cell.
pub fn split_block(
    doc: &Document,
    selection: &Selection,
    ids: &mut dyn IdSource,
) -> Option<Transaction> {
    match selection {
        Selection::CellText { .. } => {
            return crate::table_keys::table_cell_below(doc, selection, ids);
        }
        Selection::Cells { .. } => {
            let caret = crate::table_keys::table_enter_cells(doc, selection)?;
            return Some(Transaction::new(Intent::Command).select(caret));
        }
        _ => {}
    }
    let (start, end) = ordered(doc, selection)?;
    let mut build = Builder::new(doc);
    delete_range(&mut build, start, end)?;
    let id = start.block;
    let block = build.doc.get(id)?.clone();
    let text = block.content.to_inline();
    let here = Selection::caret(id, 0);
    let enter = build.doc.registry().enter(&block.kind);
    if matches!(block.content, Content::Plain(_)) || enter == Enter::LineBreak {
        let mut line = String::from("\n");
        if block.kind.is(kinds::CODE) {
            // Only copy indentation before the split. The suffix stays on the new line.
            let before = text.text().get(..start.offset)?;
            let prefix = before.rsplit('\n').next()?;
            let indent = prefix.len() - prefix.trim_start_matches([' ', '\t']).len();
            line.push_str(&prefix[..indent]);
        }
        let with = InlineText::plain(&line);
        build.push(replace_op(&build.doc, id, start.offset..start.offset, with)?)?;
        return done(build, Selection::caret(id, start.offset + line.len()), Intent::Typing);
    }
    // A caret inside a grapheme (typed text joined the one after it)
    // splits after that grapheme, which stays whole.
    let at = ceil_grapheme(text.text(), start.offset);
    let paragraph = block.kind.is(kinds::PARAGRAPH);
    if text.is_empty() && !paragraph {
        if build.doc.parent(id).is_some() {
            lift(&mut build, id)?;
        } else {
            to_paragraph(&mut build, id)?;
        }
        return done(build, here, Intent::Command);
    }
    if text.is_empty() && build.doc.parent(id).is_some() {
        lift(&mut build, id)?;
        return done(build, here, Intent::Command);
    }
    let parent = build.doc.parent(id);
    let index = build.doc.index_in_parent(id)?;
    let new = ids.next_id();
    let continues = enter == Enter::SameKind;
    if at == 0 && !text.is_empty() {
        // An empty block appears above; the text keeps its block.
        let kind = if continues { block.kind.as_str() } else { kinds::PARAGRAPH };
        build.push(Op::InsertBlock { parent, index, block: BlockDraft::new(new, kind) })?;
        return done(build, here, Intent::Command);
    }
    let tail = text.slice(at..text.len());
    build.push(Op::ReplaceText { id, range: at..text.len(), with: InlineText::new() })?;
    let kind = if continues { block.kind.as_str() } else { kinds::PARAGRAPH };
    let draft = BlockDraft::new(new, kind).text(tail);
    let has_children = !block.children.is_empty();
    let op = if has_children && build.doc.registry().allows_child(&block.kind, &draft.kind) {
        Op::InsertBlock { parent: Some(id), index: 0, block: draft }
    } else {
        Op::InsertBlock { parent, index: index + 1, block: draft }
    };
    build.push(op)?;
    done(build, Selection::caret(new, 0), Intent::Command)
}

/// Tab: each selected block becomes the last child of the sibling
/// before it, where that sibling accepts it.
pub fn indent(doc: &Document, selection: &Selection) -> Option<Transaction> {
    let mut build = Builder::new(doc);
    for id in targets(doc, selection) {
        let Some(index) = build.doc.index_in_parent(id).filter(|index| *index > 0) else {
            continue;
        };
        let prev = build.doc.children(build.doc.parent(id))[index - 1];
        let (Some(host), Some(block)) = (build.doc.get(prev), build.doc.get(id)) else {
            continue;
        };
        if !build.doc.registry().allows_child(&host.kind, &block.kind) {
            continue;
        }
        let at = host.children.len();
        build.push(Op::MoveBlock { id, parent: Some(prev), index: at })?;
    }
    done(build, selection.clone(), Intent::Command)
}

/// Shift-Tab: each selected nested block moves out to follow its
/// parent.
pub fn outdent(doc: &Document, selection: &Selection) -> Option<Transaction> {
    let mut build = Builder::new(doc);
    for id in targets(doc, selection).into_iter().rev() {
        if build.doc.parent(id).is_some() {
            lift(&mut build, id)?;
        }
    }
    done(build, selection.clone(), Intent::Command)
}

/// Moves every selected block one place among its siblings, keeping
/// their order. A block at the edge stays, and so does one held back
/// by a selected block that stayed.
fn shift(doc: &Document, selection: &Selection, down: bool) -> Option<Transaction> {
    let mut blocks = targets(doc, selection);
    if down {
        blocks.reverse();
    }
    let mut build = Builder::new(doc);
    let mut stuck: Vec<BlockId> = Vec::new();
    for id in blocks {
        let parent = build.doc.parent(id);
        let siblings = build.doc.children(parent);
        let to = build.doc.index_in_parent(id).and_then(|index| match down {
            true => Some(index + 1).filter(|to| *to < siblings.len()),
            false => index.checked_sub(1),
        });
        match to.filter(|to| !stuck.contains(&siblings[*to])) {
            Some(to) => build.push(Op::MoveBlock { id, parent, index: to })?,
            None => stuck.push(id),
        }
    }
    done(build, selection.clone(), Intent::Command)
}

pub fn move_up(doc: &Document, selection: &Selection) -> Option<Transaction> {
    shift(doc, selection, false)
}

pub fn move_down(doc: &Document, selection: &Selection) -> Option<Transaction> {
    shift(doc, selection, true)
}

/// Changes the type of the selected blocks, replacing their
/// properties with `props`. A block of a type the document does not
/// know is left as it is: what its properties mean is not known.
/// `None`, and nothing changes, when `props` do not fit what `kind`
/// declares: the whole selection is refused, not only the blocks of
/// another type.
pub fn convert_block(
    doc: &Document,
    selection: &Selection,
    kind: &str,
    props: &Props,
) -> Option<Transaction> {
    let mut build = Builder::new(doc);
    for id in targets(doc, selection) {
        let block = doc.get(id)?;
        // A table, like a block of an unknown type, is not turned into
        // anything: the rest of the selection is.
        if !doc.registry().is_known(&block.kind) || block.content.table().is_some() {
            continue;
        }
        // The type first, so that the new properties are checked
        // against the type they belong to.
        if !block.kind.is(kind) {
            build.push(Op::SetKind { id, kind: BlockKind::new(kind) })?;
        }
        retype_props(&mut build, id, props)?;
    }
    let selection = match selection.head() {
        Some(head) if content(&build.doc, head.block).is_some_and(|c| c.len() < head.offset) => {
            Selection::caret(head.block, 0)
        }
        _ => selection.clone(),
    };
    done(build, selection, Intent::Command)
}

/// Checks or unchecks a to-do.
pub fn toggle_todo(doc: &Document, id: BlockId) -> Option<Transaction> {
    let block = doc.get(id)?;
    if !block.kind.is(kinds::TODO) {
        return None;
    }
    let checked = block.props.get("checked").and_then(PropValue::as_bool).unwrap_or(false);
    let op = Op::SetProp { id, key: "checked".into(), value: Some(PropValue::Bool(!checked)) };
    Some(Transaction::new(Intent::Command).op(op))
}

/// Sets a property that a block's type declares, such as a code
/// block's language. `None` when the block or the property is unknown,
/// the value is not of the property's type, or the block has it
/// already. The selection does not move.
pub fn set_prop(doc: &Document, id: BlockId, key: &str, value: PropValue) -> Option<Transaction> {
    let block = doc.get(id)?;
    let schema = doc.registry().get(&block.kind)?;
    let def = schema.props.iter().find(|def| def.name == key)?;
    let fits = def.fits(&value);
    // As the block reads, after any migration.
    let read = doc.block_ref(id)?;
    let current = read.prop(key).unwrap_or(&def.default);
    if !fits || *current == value {
        return None;
    }
    // The first edit to a block of an older version writes its upgrade.
    let mut tx = Transaction::new(Intent::Command);
    tx.ops = doc.upgrade_ops(id);
    Some(tx.op(Op::SetProp { id, key: key.to_owned(), value: Some(value) }))
}

/// Sets a tune, a setting any block can carry such as its background,
/// on every block of the selection; `None` clears it. `None` when no
/// block changes. A block from a newer version of its type is skipped.
/// The selection does not move; one undo step.
pub fn set_tune(
    doc: &Document,
    selection: &Selection,
    key: &str,
    value: Option<PropValue>,
) -> Option<Transaction> {
    let mut tx = Transaction::new(Intent::Command);
    for id in targets(doc, selection) {
        // A block from a newer version is not edited here: the rest of
        // the selection still takes the tune.
        if doc.get(id)?.tunes.get(key) != value.as_ref() && !doc.is_newer(id) {
            // The first edit to a block of an older version writes its
            // upgrade.
            tx.ops.extend(doc.upgrade_ops(id));
            tx = tx.op(Op::SetTune { id, key: key.to_owned(), value: value.clone() });
        }
    }
    (!tx.ops.is_empty()).then(|| Transaction { selection: Some(selection.clone()), ..tx })
}

/// Select-all grows in steps: the block's text, then the block, then
/// every top-level block. In a table: the cell's text, then every
/// cell, then every top-level block.
pub fn select_all(doc: &Document, selection: &Selection) -> Option<Selection> {
    match selection {
        Selection::CellText { .. } | Selection::Cells { .. } => {
            crate::cell::select_all(doc, selection)
                .or_else(|| Some(Selection::Blocks(doc.root().to_vec())))
        }
        Selection::Text { .. } => {
            let (start, end) = ordered(doc, selection)?;
            let len = content(doc, end.block)?.len();
            if start.block == end.block && (start.offset > 0 || end.offset < len) {
                Some(Selection::range(start.block, 0, len))
            } else {
                Some(Selection::Blocks(targets(doc, selection)))
            }
        }
        _ => Some(Selection::Blocks(doc.root().to_vec())),
    }
}
