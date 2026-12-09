// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A table and its cells as commands see them, and the text commands
//! over a cell (B37): typing, deleting and select-all with the caret
//! or a range in a cell, and typing or deleting with cells selected.

use std::ops::Range;

use editor_model::{
    BlockId, CellKey, Document, InlineText, Intent, Marks, Op, Selection, Table, Transaction,
    next_grapheme, next_word, prev_grapheme, prev_word,
};

use crate::build::{ceil_grapheme, floor_grapheme, past_grapheme};
use crate::text::Unit;

/// The table block `id` as commands may edit it: a block of a known
/// type whose content is a table, and not from a newer version.
pub fn table_of(doc: &Document, id: BlockId) -> Option<&Table> {
    if doc.is_newer(id) {
        return None;
    }
    doc.editable(id)?.table()
}

/// A cell's text, empty for an empty cell.
pub(crate) fn cell_text(table: &Table, key: CellKey) -> &str {
    table.cell(key).map_or("", InlineText::text)
}

/// A caret or range in a cell that exists, takes edits and has both
/// ends on character boundaries of its text.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CellAt {
    pub table: BlockId,
    pub cell: CellKey,
    pub anchor: usize,
    pub head: usize,
}

impl CellAt {
    pub fn start(&self) -> usize {
        self.anchor.min(self.head)
    }

    pub fn end(&self) -> usize {
        self.anchor.max(self.head)
    }

    pub fn range(&self) -> Range<usize> {
        self.start()..self.end()
    }
}

/// The cell a [`Selection::CellText`] names, when it may be edited. An
/// end inside a grapheme is taken back to the grapheme's start, so no
/// edit lands between a letter and its accent.
pub(crate) fn cell_at(doc: &Document, selection: &Selection) -> Option<CellAt> {
    let Selection::CellText { table, cell, anchor, head, .. } = selection else { return None };
    let found = table_of(doc, *table)?;
    if !found.has_cell(*cell) || found.held_back(*cell) {
        return None;
    }
    let text = cell_text(found, *cell);
    let fits = |at: usize| at <= text.len() && text.is_char_boundary(at);
    (fits(*anchor) && fits(*head)).then(|| CellAt {
        table: *table,
        cell: *cell,
        anchor: floor_grapheme(text, *anchor),
        head: floor_grapheme(text, *head),
    })
}

/// The cells a [`Selection::Cells`] covers that are in its table, in
/// table order, with the anchor cell.
pub(crate) struct CellsAt {
    pub table: BlockId,
    pub cells: Vec<CellKey>,
    pub anchor: CellKey,
    pub head: CellKey,
}

pub(crate) fn cells_at(doc: &Document, selection: &Selection) -> Option<CellsAt> {
    let Selection::Cells { table, rows, columns } = selection else { return None };
    let found = table_of(doc, *table)?;
    let anchor = CellKey::new(*rows.first()?, *columns.first()?);
    let head = CellKey::new(*rows.last()?, *columns.last()?);
    if !found.has_cell(anchor) || !found.has_cell(head) {
        return None;
    }
    let cells = found
        .rows()
        .iter()
        .filter(|row| rows.contains(row))
        .flat_map(|row| {
            found
                .columns()
                .iter()
                .filter(|column| columns.contains(&column.id))
                .map(|column| CellKey::new(*row, column.id))
        })
        .collect();
    Some(CellsAt { table: *table, cells, anchor, head })
}

/// The operation that replaces `range` of a cell's text with `with`,
/// widened to whole graphemes as [`crate::build::replace_op`] does for
/// a block's text.
pub(crate) fn cell_replace_op(
    table: &Table,
    id: BlockId,
    cell: CellKey,
    range: Range<usize>,
    with: InlineText,
) -> Option<Op> {
    let text = cell_text(table, cell);
    let fits = range.start <= range.end
        && range.end <= text.len()
        && text.is_char_boundary(range.start)
        && text.is_char_boundary(range.end);
    if !fits {
        return None;
    }
    let (start, end) = (floor_grapheme(text, range.start), ceil_grapheme(text, range.end));
    if (start, end) == (range.start, range.end) {
        return Some(Op::ReplaceCellText { table: id, cell, range, with });
    }
    let old = table.cell(cell).cloned().unwrap_or_default();
    let mut joined = old.slice(start..range.start);
    joined.append(&with);
    joined.append(&old.slice(range.end..end));
    Some(Op::ReplaceCellText { table: id, cell, range: start..end, with: joined })
}

/// An operation that empties a cell, or none for an empty one.
pub(crate) fn clear_op(table: &Table, id: BlockId, cell: CellKey) -> Option<Op> {
    let len = table.cell(cell)?.len();
    Some(Op::ReplaceCellText { table: id, cell, range: 0..len, with: InlineText::new() })
}

/// Types `text` in a cell, over the selected range, or into the anchor
/// cell in place of its text when cells are selected.
pub(crate) fn insert_text(
    doc: &Document,
    selection: &Selection,
    text: &str,
    marks: Option<Marks>,
) -> Option<Transaction> {
    let at = match cell_at(doc, selection) {
        Some(at) => at,
        None => {
            let cells = cells_at(doc, selection)?;
            let len = table_of(doc, cells.table)?.cell(cells.anchor).map_or(0, InlineText::len);
            CellAt { table: cells.table, cell: cells.anchor, anchor: 0, head: len }
        }
    };
    if text.is_empty() {
        return None;
    }
    let table = table_of(doc, at.table)?;
    let marks = marks.unwrap_or_else(|| {
        table.cell(at.cell).map(|inline| inline.marks_at(at.start())).unwrap_or_default()
    });
    let op =
        cell_replace_op(table, at.table, at.cell, at.range(), InlineText::styled(text, marks))?;
    let Op::ReplaceCellText { range, with, .. } = &op else { return None };
    let old = cell_text(table, at.cell);
    let new = [&old[..range.start], with.text(), &old[range.end..]].concat();
    let caret = past_grapheme(&new, (at.start() + text.len()).min(new.len()));
    Some(
        Transaction::new(Intent::Typing)
            .op(op)
            .select(Selection::cell_caret(at.table, at.cell, caret)),
    )
}

/// Deletes the selected text of a cell, or clears the selected cells
/// and leaves the selection on them.
pub(crate) fn delete_selection(doc: &Document, selection: &Selection) -> Option<Transaction> {
    if let Some(cells) = cells_at(doc, selection) {
        let table = table_of(doc, cells.table)?;
        let ops: Vec<Op> =
            cells.cells.iter().filter_map(|cell| clear_op(table, cells.table, *cell)).collect();
        if ops.is_empty() {
            return None;
        }
        let mut tx = Transaction::new(Intent::Delete).select(selection.clone());
        tx.ops = ops;
        return Some(tx);
    }
    let at = cell_at(doc, selection)?;
    if at.start() == at.end() {
        return None;
    }
    remove(doc, at, at.range())
}

fn remove(doc: &Document, at: CellAt, range: Range<usize>) -> Option<Transaction> {
    let table = table_of(doc, at.table)?;
    let op = cell_replace_op(table, at.table, at.cell, range, InlineText::new())?;
    let Op::ReplaceCellText { range, .. } = &op else { return None };
    let caret = Selection::cell_caret(at.table, at.cell, range.start);
    Some(Transaction::new(Intent::Delete).op(op).select(caret))
}

/// Backspace in a cell: the selection, or the unit before the caret.
/// At the start of the cell it does nothing: cells never join.
pub(crate) fn delete_backward(
    doc: &Document,
    selection: &Selection,
    unit: Unit,
) -> Option<Transaction> {
    let at = match cell_at(doc, selection) {
        Some(at) if at.anchor == at.head => at,
        _ => return delete_selection(doc, selection),
    };
    let text = cell_text(table_of(doc, at.table)?, at.cell);
    if at.head == 0 {
        return None;
    }
    let from = match unit {
        Unit::Grapheme => prev_grapheme(text, at.head),
        Unit::Word => prev_word(text, at.head),
    };
    remove(doc, at, from..at.head)
}

/// Delete in a cell: the selection, or the unit after the caret. At the
/// end of the cell it does nothing.
pub(crate) fn delete_forward(
    doc: &Document,
    selection: &Selection,
    unit: Unit,
) -> Option<Transaction> {
    let at = match cell_at(doc, selection) {
        Some(at) if at.anchor == at.head => at,
        _ => return delete_selection(doc, selection),
    };
    let text = cell_text(table_of(doc, at.table)?, at.cell);
    if at.head >= text.len() {
        return None;
    }
    let to = match unit {
        Unit::Grapheme => next_grapheme(text, at.head),
        Unit::Word => next_word(text, at.head),
    };
    remove(doc, at, at.head..to)
}

/// Every cell of a table, as a selection.
pub(crate) fn all_cells(table: &Table, id: BlockId) -> Option<Selection> {
    let rows = table.rows().to_vec();
    let columns: Vec<_> = table.columns().iter().map(|column| column.id).collect();
    (!rows.is_empty() && !columns.is_empty()).then_some(Selection::Cells {
        table: id,
        rows,
        columns,
    })
}

/// Select-all from a cell: the cell's text, then every cell, then the
/// document.
pub(crate) fn select_all(doc: &Document, selection: &Selection) -> Option<Selection> {
    let whole_document = || Some(Selection::Blocks(doc.root().to_vec()));
    if let Some(at) = cell_at(doc, selection) {
        let table = table_of(doc, at.table)?;
        let len = cell_text(table, at.cell).len();
        if at.range() != (0..len) {
            return Some(Selection::cell_range(at.table, at.cell, 0, len));
        }
        return all_cells(table, at.table).or_else(whole_document);
    }
    let cells = cells_at(doc, selection)?;
    let table = table_of(doc, cells.table)?;
    let every = table.rows().len() * table.columns().len();
    if cells.cells.len() < every {
        return all_cells(table, cells.table);
    }
    whole_document()
}

/// What a selected range of a cell's text copies: that text, as one
/// paragraph.
pub(crate) fn copy_text(doc: &Document, selection: &Selection) -> Option<Document> {
    let at = cell_at(doc, selection)?;
    if at.start() == at.end() {
        return None;
    }
    let text = table_of(doc, at.table)?.cell(at.cell)?.slice(at.range());
    let mut out = Document::with_limits(doc.registry().clone(), doc.limits().clone());
    let block = editor_model::BlockDraft::new(at.table, editor_model::kinds::PARAGRAPH).text(text);
    out.apply(&Op::InsertBlock { parent: None, index: 0, block }).ok()?;
    Some(out)
}
