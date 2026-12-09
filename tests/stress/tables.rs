// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Random table operations straight on the model, valid or not, under
//! small limits: none panics, a refused one changes nothing, and every
//! result keeps the table invariants and the limits.

use std::collections::HashSet;
use std::sync::Arc;

use editor_model::{
    Align, BlockDraft, BlockId, BlockKind, BlockSchema, CellKey, ChildPolicy, Column, ColumnId,
    ColumnSetting, ContentKind, Document, InlineText, Limits, Mark, MarkKind, Op, Registry, RowId,
    TableDraft,
};
use editor_qa::{PIECES, Rng, table_problems};

const LIMITS: Limits = Limits {
    table_rows: 6,
    table_columns: 4,
    table_cells: 12,
    document_cells: 20,
    cell_text_bytes: 24,
    cell_runs: 4,
    ..Limits::DEFAULT
};

fn registry() -> Arc<Registry> {
    let mut registry = editor_blocks::standard_registry();
    registry.register(BlockSchema::new("table", ContentKind::Table, ChildPolicy::None)).unwrap();
    Arc::new(registry)
}

/// IDs come from a small pool, so that they are often already there.
fn row(rng: &mut Rng) -> RowId {
    RowId(rng.below(9) as u128)
}

fn column(rng: &mut Rng) -> ColumnId {
    ColumnId(rng.below(7) as u128)
}

fn key(rng: &mut Rng) -> CellKey {
    CellKey::new(row(rng), column(rng))
}

fn width(rng: &mut Rng) -> Option<f64> {
    let widths = [None, Some(2.0), Some(14.5), Some(60.0), Some(1.0), Some(61.0), Some(f64::NAN)];
    *rng.pick(&widths)
}

fn text(rng: &mut Rng) -> InlineText {
    let count = rng.below(4);
    InlineText::plain(&rng.text(PIECES, count))
}

/// A draft that mostly holds together: now and then its IDs and cells
/// are repeated or unknown and its widths out of range.
fn draft(rng: &mut Rng) -> TableDraft {
    let bad = rng.chance(20);
    let mut rows: Vec<RowId> = (0..1 + rng.below(5)).map(|_| row(rng)).collect();
    let mut columns: Vec<ColumnId> = (0..1 + rng.below(4)).map(|_| column(rng)).collect();
    if !bad {
        rows.sort();
        rows.dedup();
        columns.sort();
        columns.dedup();
    }
    let columns = columns.iter().map(|id| {
        let width = if bad { width(rng) } else { Some(4.0) };
        let mut column = Column::new(*id);
        column.width = width;
        column
    });
    let mut draft = TableDraft::new(rows, columns.collect());
    let mut cells = HashSet::new();
    for _ in 0..rng.below(12) {
        let key = if bad {
            key(rng)
        } else {
            CellKey::new(*rng.pick(&draft.rows), rng.pick(&draft.columns).id)
        };
        if bad || cells.insert(key) {
            let text = text(rng);
            draft = draft.cell(key, text);
        }
    }
    draft
}

fn random_op(doc: &Document, rng: &mut Rng, next: &mut u128) -> Op {
    let flat = doc.flat();
    let tables: Vec<BlockId> =
        flat.iter().copied().filter(|id| doc.get(*id).unwrap().content.table().is_some()).collect();
    let table = if tables.is_empty() || rng.chance(10) {
        if flat.is_empty() || rng.chance(20) { BlockId(999) } else { *rng.pick(&flat) }
    } else {
        *rng.pick(&tables)
    };
    // A document without tables mostly gets one.
    let pick = if tables.is_empty() && rng.chance(60) { 0 } else { rng.below(16) };
    let index = |rng: &mut Rng, len: usize| rng.below(len + 2);
    let shown = doc.get(table).and_then(|block| block.content.table());
    let rows = shown.map_or(0, |t| t.rows().len());
    let columns = shown.map_or(0, |t| t.columns().len());
    let cell_len = |key: CellKey| shown.and_then(|t| t.cell(key)).map_or(0, InlineText::len);
    let mark = |rng: &mut Rng| *rng.pick(&[MarkKind::Bold, MarkKind::Italic, MarkKind::Code]);
    let listed_rows = shown.map_or(Vec::new(), |t| t.rows().to_vec());
    let listed_columns: Vec<ColumnId> =
        shown.map_or(Vec::new(), |t| t.columns().iter().map(|c| c.id).collect());
    let row = |rng: &mut Rng| {
        if listed_rows.is_empty() || rng.chance(25) { row(rng) } else { *rng.pick(&listed_rows) }
    };
    let column = |rng: &mut Rng| {
        if listed_columns.is_empty() || rng.chance(25) {
            column(rng)
        } else {
            *rng.pick(&listed_columns)
        }
    };
    let key = |rng: &mut Rng| CellKey::new(row(rng), column(rng));
    match pick {
        0 | 1 => {
            *next += 1;
            let kind = if rng.chance(70) { "table" } else { "paragraph" };
            let mut block = BlockDraft::new(BlockId(*next), kind);
            if rng.chance(85) {
                block = block.table(draft(rng));
            }
            Op::InsertBlock { parent: None, index: rng.below(doc.root().len() + 1), block }
        }
        // Removing a table now and then, so that there are tables to edit.
        2 if rng.chance(20) => Op::RemoveBlock { id: table },
        2 => Op::SetProp { id: table, key: "$table".into(), value: Some(1.into()) },
        3 => Op::InsertRow { table, index: index(rng, rows), row: RowId(rng.below(9) as u128) },
        4 => Op::RemoveRow { table, row: row(rng) },
        5 => Op::MoveRow { table, row: row(rng), index: index(rng, rows) },
        6 => {
            let id = ColumnId(rng.below(7) as u128);
            let mut column = Column::new(id);
            (column.width, column.align) = (width(rng), Some(Align::Center));
            Op::InsertColumn { table, index: index(rng, columns), column }
        }
        7 => Op::RemoveColumn { table, column: column(rng) },
        8 => Op::MoveColumn { table, column: column(rng), index: index(rng, columns) },
        9 => {
            let set = if rng.chance(50) {
                ColumnSetting::Width(width(rng))
            } else {
                ColumnSetting::Align(rng.chance(50).then_some(Align::Left))
            };
            Op::SetColumn { table, column: column(rng), set }
        }
        10..=12 => {
            // Mostly a cell that is there, as typing would.
            let cell = key(rng);
            let len = cell_len(cell);
            let (a, b) = (rng.below(len + 2), rng.below(len + 2));
            Op::ReplaceCellText { table, cell, range: a.min(b)..a.max(b), with: text(rng) }
        }
        13 => {
            let cell = key(rng);
            let len = cell_len(cell);
            let (a, b) = (rng.below(len + 1), rng.below(len + 1));
            let range = a.min(b)..a.max(b);
            if rng.chance(60) {
                Op::AddCellMark { table, cell, range, mark: Mark::new(mark(rng), None) }
            } else {
                Op::RemoveCellMark { table, cell, range, kind: mark(rng) }
            }
        }
        14 => {
            let kind = BlockKind::new(rng.pick(&["table", "paragraph", "divider"]));
            Op::SetKind { id: table, kind }
        }
        _ => Op::ReplaceText { id: table, range: 0..rng.below(2), with: text(rng) },
    }
}

/// The limits hold for a document made only of edits made here.
fn within_limits(doc: &Document) -> Vec<String> {
    let mut out = Vec::new();
    for id in doc.flat() {
        let Some(table) = doc.get(id).and_then(|block| block.content.table()) else { continue };
        if table.rows().len() > LIMITS.table_rows
            || table.columns().len() > LIMITS.table_columns
            || table.filled() > LIMITS.table_cells
        {
            out.push(format!("{id} is past a table limit"));
        }
        for (key, text) in table.filled_cells() {
            if text.len() > LIMITS.cell_text_bytes || text.runs().len() > LIMITS.cell_runs {
                out.push(format!("{id}: cell {key:?} is past a cell limit"));
            }
        }
        if doc.over_limit(id).is_some() {
            out.push(format!("{id} is flagged"));
        }
    }
    if doc.filled_cells() > LIMITS.document_cells {
        out.push("the document is past its cell limit".into());
    }
    out
}

#[test]
fn random_table_operations_keep_the_invariants() {
    let (mut taken, mut refused) = (0, 0);
    for seed in 1..=40 {
        let mut rng = Rng::new(seed);
        let mut doc = Document::with_limits(registry(), LIMITS);
        let mut next = 0u128;
        for step in 0..300 {
            let op = random_op(&doc, &mut rng, &mut next);
            let before = doc.clone();
            match doc.apply(&op) {
                Ok(()) => {
                    taken += 1;
                    assert!(doc.revision() > before.revision());
                }
                Err(_) => {
                    refused += 1;
                    assert_eq!(doc.flat(), before.flat(), "seed {seed}, step {step}: {op:?}");
                    for id in doc.flat() {
                        assert_eq!(doc.get(id), before.get(id), "seed {seed}: refused {op:?}");
                    }
                    assert_eq!(doc.filled_cells(), before.filled_cells());
                }
            }
            let mut found = table_problems(&doc);
            found.extend(within_limits(&doc));
            assert!(found.is_empty(), "seed {seed}, step {step}, after {op:?}: {found:#?}");
        }
    }
    // Both kinds of outcome are exercised.
    assert!(taken > 3_000 && refused > 3_000, "{taken} taken, {refused} refused");
}

/// A snapshot taken before table edits is unchanged by them.
#[test]
fn table_snapshots_are_immutable() {
    let mut rng = Rng::new(11);
    let mut doc = Document::with_limits(registry(), LIMITS);
    let mut next = 0u128;
    let mut kept = Vec::new();
    for step in 0..400 {
        if step % 40 == 0 {
            kept.push((doc.clone(), editor_qa::fingerprint(&doc)));
        }
        let op = random_op(&doc, &mut rng, &mut next);
        let _ = doc.apply(&op);
    }
    for (snapshot, print) in kept {
        assert_eq!(editor_qa::fingerprint(&snapshot), print);
    }
}
