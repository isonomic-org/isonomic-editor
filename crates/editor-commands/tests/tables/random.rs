// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Random sequences of commands in and around tables, from fixed
//! seeds: none panics, every transaction a command returns is accepted
//! whole by the model, and after each one the document's invariants
//! hold and the selection names what is there.

use editor_commands::*;
use editor_model::*;

use crate::support::*;

/// A small seeded generator, so a failure replays.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        (!items.is_empty()).then(|| &items[self.below(items.len())])
    }
}

const TEXTS: [&str; 8] = ["a", "é", "e\u{301}", "\u{301}", "👍🏽", "\u{1F3FD}", " word ", "\n"];
const TOWARD: [Toward; 4] = [Toward::Left, Toward::Right, Toward::Up, Toward::Down];

/// The tables of the document.
fn tables(doc: &Document) -> Vec<BlockId> {
    doc.flat()
        .into_iter()
        .filter(|id| doc.get(*id).is_some_and(|b| b.content.table().is_some()))
        .collect()
}

/// A selection somewhere in the document: in a table's cells or text,
/// in a block's text, or of blocks; sometimes one that does not fit.
fn some_selection(doc: &Document, rng: &mut Rng) -> Selection {
    let tables = tables(doc);
    if let Some(id) = rng.pick(&tables).copied().filter(|_| rng.below(4) > 0) {
        let table = doc.get(id).and_then(|b| b.content.table()).unwrap();
        let (Some(row), Some(column)) = (rng.pick(table.rows()), rng.pick(table.columns())) else {
            return Selection::Blocks(vec![id]);
        };
        let cell = CellKey::new(*row, column.id);
        if rng.below(3) == 0 {
            let other = CellKey::new(
                *rng.pick(table.rows()).unwrap(),
                rng.pick(table.columns()).unwrap().id,
            );
            return Selection::Cells {
                table: id,
                rows: vec![cell.row, other.row],
                columns: vec![cell.column, other.column],
            };
        }
        let text = table.cell(cell).map_or("", InlineText::text);
        let len = text.len() + usize::from(rng.below(10) == 0);
        let (a, h) = (rng.below(len + 1), rng.below(len + 1));
        return Selection::cell_range(id, cell, a, h);
    }
    let flat = doc.flat();
    let Some(id) = rng.pick(&flat).copied() else { return Selection::Blocks(Vec::new()) };
    if rng.below(5) == 0 {
        return Selection::Blocks(vec![id]);
    }
    let len = doc.get(id).map_or(0, |b| b.content.len());
    Selection::caret(id, rng.below(len + 1))
}

/// A row or column ID of a table, or one that is in none.
fn some_line(doc: &Document, id: BlockId, rows: bool, rng: &mut Rng) -> PropValue {
    let table = doc.get(id).and_then(|b| b.content.table());
    let lines: Vec<u128> = match (table, rows) {
        (Some(table), true) => table.rows().iter().map(|r| r.0).collect(),
        (Some(table), false) => table.columns().iter().map(|c| c.id.0).collect(),
        (None, _) => Vec::new(),
    };
    let line = rng.pick(&lines).copied().filter(|_| rng.below(8) > 0).unwrap_or(12345);
    hex(line)
}

/// One step: a command chosen at random, run on the document.
fn step(
    doc: &Document,
    selection: &Selection,
    rng: &mut Rng,
    ids: &mut SeqIds,
) -> Option<Transaction> {
    let text = TEXTS[rng.below(TEXTS.len())];
    let toward = TOWARD[rng.below(TOWARD.len())];
    let as_tx = |selection: Option<Selection>| {
        selection.map(|s| Transaction::new(Intent::Command).select(s))
    };
    let target = rng.pick(&tables(doc)).copied();
    let rows = rng.below(2) == 0;
    match rng.below(22) {
        0..=3 => insert_text(doc, selection, text, None),
        4 => delete_backward(doc, selection, Unit::Grapheme),
        5 => delete_forward(doc, selection, Unit::Word),
        6 => toggle_mark(doc, selection, MarkKind::Bold, None),
        7 => table_next_cell(doc, selection, ids),
        8 => table_previous_cell(doc, selection),
        9 => split_block(doc, selection, ids),
        10 => as_tx(table_leave_cell(doc, selection, toward)),
        11 => as_tx(table_extend_cells(doc, selection, toward)),
        12 => as_tx(table_step_cells(doc, selection, toward)),
        13 => as_tx(select_all(doc, selection)),
        14 => as_tx(lift_selection(doc, selection)),
        n => {
            let names = [
                "table_insert",
                "table_insert_rows",
                "table_remove_rows",
                "table_move_rows",
                "table_duplicate_rows",
                "table_clear",
                "table_set_column",
            ];
            let mut name = names[n - 15].to_owned();
            if !rows && name.ends_with("rows") {
                name = name.replace("rows", "columns");
            }
            let line = some_line(doc, target?, rows, rng);
            let args = match name.as_str() {
                "table_insert" => args(&[("rows", PropValue::Int(rng.below(3) as i64 + 1))]),
                "table_insert_rows" | "table_insert_columns" => {
                    args(&[("at", line), ("count", PropValue::Int(rng.below(3) as i64 + 1))])
                }
                "table_move_rows" | "table_move_columns" if rng.below(2) == 0 => {
                    args(&[("by", PropValue::Int(if rng.below(2) == 0 { -1 } else { 1 }))])
                }
                "table_move_rows" | "table_move_columns" => {
                    args(&[("to", PropValue::Int(rng.below(4) as i64))])
                }
                "table_set_column" => args(&[("width", PropValue::Int(rng.below(70) as i64))]),
                _ if rng.below(2) == 0 => PropValue::Null,
                _ => args(&[(if rows { "rows" } else { "columns" }, PropValue::List(vec![line]))]),
            };
            let target = if name == "table_insert" { None } else { target };
            let mut cx = CommandCx::new(doc, selection, target, ids);
            let edit = command(&name).run(&mut cx, &args)?;
            Some(edit.into_transaction(Intent::Command))
        }
    }
}

#[test]
fn random_commands_in_and_around_tables_keep_the_invariants() {
    let (mut applied, mut table_edits, mut list_edits) = (0, 0, 0);
    for seed in 1..=24u64 {
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let limits =
            Limits { table_rows: 6, table_columns: 5, table_cells: 20, ..Limits::default() };
        let mut doc = doc_with_limits(draft(3, 3), limits);
        let mut ids = SeqIds::new(seed + 1000);
        let mut selection = caret(key(0, 0), 0);
        for at in 0..300 {
            if rng.below(6) == 0 {
                selection = some_selection(&doc, &mut rng);
            }
            let Some(tx) = step(&doc, &selection, &mut rng, &mut ids) else { continue };
            applied += 1;
            table_edits += usize::from(tx.ops.iter().any(Op::is_table_edit));
            list_edits += usize::from(tx.ops.iter().any(Op::changes_lists));
            let mut next = doc.clone();
            for op in &tx.ops {
                if let Err(error) = next.apply(op) {
                    panic!("seed {seed}, step {at}: {op:?} refused: {error}; {tx:?}");
                }
            }
            let all = Changes { changed: next.flat(), ..Changes::default() };
            for op in normalize(&next, &all, &mut ids) {
                next.apply(&op).expect("a repair");
            }
            // A selection a command gives names what is there.
            let found = problems(&next, tx.selection.as_ref());
            if let Some(after) = tx.selection.clone() {
                selection = after;
            }
            assert!(found.is_empty(), "seed {seed}, step {at}: {found:#?} after {tx:?}");
            doc = next;
        }
    }
    // The sequences reach the tables, not only the text around them.
    println!("{applied} transactions, {table_edits} table edits, {list_edits} list edits");
    assert!(applied > 2000 && table_edits > 800 && list_edits > 200);
}
