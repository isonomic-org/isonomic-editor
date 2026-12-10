// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A store with rows not read accepts and refuses exactly what one that
//! read every cell does (B36): the same transactions, made on two
//! replicas of the same bytes, one read whole and one not, are taken or
//! refused alike and leave the same document.

use editor_model::*;
use editor_store::Store;

use crate::support::*;

/// Applies `ops` on both; both take it or both refuse it, and the one
/// with rows not read shows what the other does in the rows it read.
#[track_caller]
fn both(eager: &mut Store, lazy: &mut Store, ops: Vec<Op>, place: &str) -> bool {
    let one = eager.apply(&tx(ops.clone()), None).is_ok();
    let two = lazy.apply(&tx(ops), None).is_ok();
    assert_eq!(one, two, "{place}: taken by the store read whole, and by the other");
    assert_reads_as(lazy, eager, place);
    one
}

fn twins(store: &Store, limits: &Limits) -> (Store, Store) {
    (open_read(store, 2, limits), open_under(store, 3, limits))
}

#[test]
fn a_table_inserted_is_refused_at_the_document_limit_as_when_every_cell_is_read() {
    let limits = Limits { document_cells: 10, ..Limits::DEFAULT };
    let (mut eager, mut lazy) = twins(&store_with(1, 3, 3), &limits);
    assert!(lazy.pending());
    let mut draft =
        TableDraft::new(vec![row(50)], (0..3).map(|c| Column::new(col(50 + c))).collect());
    for c in 0..3 {
        draft = draft.cell(CellKey::new(row(50), col(50 + c)), InlineText::plain("p"));
    }
    let block = BlockDraft::new(BlockId(12), "table").table(draft.clone());
    let insert = Op::InsertBlock { parent: None, index: 1, block };
    assert!(!both(&mut eager, &mut lazy, vec![insert], "three more cells"));
    // One fits.
    let mut one = draft;
    one.cells.truncate(1);
    let block = BlockDraft::new(BlockId(12), "table").table(one);
    let insert = Op::InsertBlock { parent: None, index: 1, block };
    assert!(both(&mut eager, &mut lazy, vec![insert], "one more cell"));
}

#[test]
fn several_fills_in_one_transaction_are_refused_at_the_table_limit_alike() {
    let limits = Limits { table_cells: 7, ..Limits::DEFAULT };
    let (mut eager, mut lazy) = twins(&store_with(1, 3, 2), &limits);
    lazy.read_rows(TABLE, &[row(0)]);
    let insert = Op::InsertRow { table: TABLE, index: 3, row: row(3) };
    assert!(both(&mut eager, &mut lazy, vec![insert], "a new row"));
    let fills = vec![write(key(3, 0), 0..0, "a"), write(key(3, 1), 0..0, "b")];
    assert!(!both(&mut eager, &mut lazy, fills, "two fills past the limit"));
    assert!(both(&mut eager, &mut lazy, vec![write(key(3, 0), 0..0, "a")], "one fill"));
    assert_eq!(lazy.snapshot().over_limit(TABLE), None);
}

/// A fixed sequence of numbers for a seed.
struct Seq(u64);

impl Seq {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        if n == 0 { 0 } else { (self.next() % n as u64) as usize }
    }
}

const LIMITS: Limits = Limits {
    table_rows: 8,
    table_columns: 4,
    table_cells: 10,
    document_cells: 16,
    cell_text_bytes: 6,
    ..Limits::DEFAULT
};

/// Two sparse tables, eight and six filled cells, and a paragraph.
fn start() -> Store {
    let mut store = Store::new(registry(), 1);
    let mut ops = Vec::new();
    for (at, (id, base, filled)) in
        [(TABLE, 0, 8usize), (BlockId(12), 50, 6)].into_iter().enumerate()
    {
        let rows: Vec<RowId> = (0..6).map(|r| row(base + r)).collect();
        let mut draft = TableDraft::new(rows, (0..3).map(|c| Column::new(col(base + c))).collect());
        for n in 0..filled as u128 {
            let cell = CellKey::new(row(base + (n * 5) % 6), col(base + n % 3));
            if !draft.cells.iter().any(|(k, _)| *k == cell) {
                draft = draft.cell(cell, InlineText::plain("ab"));
            }
        }
        let block = BlockDraft::new(id, "table").table(draft);
        ops.push(Op::InsertBlock { parent: None, index: at, block });
    }
    let after = BlockDraft::new(BlockId(11), kinds::PARAGRAPH).text(InlineText::plain("after"));
    ops.push(Op::InsertBlock { parent: None, index: 2, block: after });
    store.apply(&tx(ops), None).unwrap();
    store
}

/// One random transaction, made from what the store read whole shows.
fn transaction(eager: &Store, seq: &mut Seq, fresh: &mut u128) -> Vec<Op> {
    let doc = eager.snapshot();
    let tables: Vec<BlockId> = doc
        .flat()
        .into_iter()
        .filter(|id| doc.get(*id).is_some_and(|b| b.content.table().is_some()))
        .collect();
    if tables.is_empty() {
        return Vec::new();
    }
    let id = tables[seq.below(tables.len())];
    let Some(table) = doc.get(id).and_then(|b| b.content.table().cloned()) else {
        return Vec::new();
    };
    let (rows, columns) = (table.rows().to_vec(), table.columns().to_vec());
    let pick = |seq: &mut Seq| -> Option<CellKey> {
        if rows.is_empty() || columns.is_empty() {
            return None;
        }
        Some(CellKey::new(rows[seq.below(rows.len())], columns[seq.below(columns.len())].id))
    };
    *fresh += 1;
    match seq.below(7) {
        // Several cells written at once, as a paste does.
        0..=2 => {
            let mut ops = Vec::new();
            for _ in 0..1 + seq.below(4) {
                let Some(cell) = pick(seq) else { break };
                let len = table.cell(cell).map_or(0, |t| t.len());
                let range = if seq.below(3) == 0 { 0..len } else { 0..0 };
                let with = InlineText::plain("xy");
                ops.push(Op::ReplaceCellText { table: id, cell, range, with });
            }
            ops
        }
        3 => pick(seq)
            .map(|cell| {
                let len = table.cell(cell).map_or(0, |t| t.len());
                vec![Op::ReplaceCellText {
                    table: id,
                    cell,
                    range: 0..len,
                    with: InlineText::new(),
                }]
            })
            .unwrap_or_default(),
        4 => {
            let row = RowId(20_000 + *fresh);
            let index = seq.below(rows.len() + 1);
            let mut ops = vec![Op::InsertRow { table: id, index, row }];
            for column in columns.iter().take(seq.below(columns.len() + 1)) {
                let cell = CellKey::new(row, column.id);
                ops.push(Op::ReplaceCellText {
                    table: id,
                    cell,
                    range: 0..0,
                    with: InlineText::plain("n"),
                });
            }
            ops
        }
        5 if !rows.is_empty() => {
            vec![Op::RemoveRow { table: id, row: rows[seq.below(rows.len())] }]
        }
        _ => {
            // A table pasted in, with a few filled cells.
            let (r, c) = (RowId(30_000 + *fresh), ColumnId(30_000 + *fresh));
            let mut draft =
                TableDraft::new(vec![r], vec![Column::new(c), Column::new(ColumnId(c.0 + 1))]);
            for n in 0..seq.below(3) as u128 {
                draft = draft.cell(CellKey::new(r, ColumnId(c.0 + n)), InlineText::plain("t"));
            }
            let block = BlockDraft::new(BlockId(40_000 + *fresh), "table").table(draft);
            vec![Op::InsertBlock { parent: None, index: 0, block }]
        }
    }
}

/// Takes in what `remote` has that the store does not.
fn take_in(store: &mut Store, remote: &Store) {
    store.import(&remote.export_since(&store.version()).unwrap()).unwrap();
}

fn run(seed: u64, steps: usize) -> (usize, usize) {
    let mut seq = Seq(seed);
    let base = start();
    let (mut eager, mut lazy) = twins(&base, &LIMITS);
    // Another replica, under the default limits, whose edits both take
    // in; it takes in nothing of theirs.
    let mut remote = replica_of(&base, 9);
    let (mut fresh, mut refused) = (0, 0);
    for at in 0..steps {
        let place = format!("seed {seed}, step {at}");
        match seq.below(14) {
            10 => {
                let (one, two) = (eager.undo().is_some(), lazy.undo().is_some());
                assert_eq!(one, two, "{place}: undo");
                assert_reads_as(&lazy, &eager, &place);
            }
            11 => {
                let (one, two) = (eager.redo().is_some(), lazy.redo().is_some());
                assert_eq!(one, two, "{place}: redo");
                assert_reads_as(&lazy, &eager, &place);
            }
            12 | 13 => {
                let ops = transaction(&remote, &mut seq, &mut fresh);
                let _ = remote.apply(&tx(ops), None);
                take_in(&mut eager, &remote);
                take_in(&mut lazy, &remote);
                assert_reads_as(&lazy, &eager, &place);
            }
            0 => {
                lazy.read_more(seq.below(5));
                assert_reads_as(&lazy, &eager, &place);
            }
            1 => {
                // Both open the same bytes again, one with no cell read.
                let bytes = eager.export_snapshot().unwrap();
                eager = Store::open_with_limits(registry(), 2, &bytes, LIMITS).unwrap();
                eager.read_all();
                lazy = Store::open_with_limits(registry(), 3, &bytes, LIMITS).unwrap();
            }
            _ => {
                let ops = transaction(&eager, &mut seq, &mut fresh);
                if !ops.is_empty() && !both(&mut eager, &mut lazy, ops, &place) {
                    refused += 1;
                }
            }
        }
    }
    lazy.read_all();
    assert_reads_as(&lazy, &eager, &format!("seed {seed}, the end"));
    (refused, steps)
}

#[test]
fn a_table_read_to_count_for_a_later_one_is_flagged_as_a_fresh_load_flags_it() {
    let limits = Limits { document_cells: 4, cell_text_bytes: 6, ..Limits::DEFAULT };
    let mut store = store_with(1, 1, 3);
    // Before it, a table with a cell past the limit on a cell's text.
    let first = BlockId(20);
    let draft = TableDraft::new(vec![row(60), row(61)], vec![Column::new(col(60))])
        .cell(CellKey::new(row(60), col(60)), InlineText::plain(&"y".repeat(17)))
        .cell(CellKey::new(row(61), col(60)), InlineText::plain("x"));
    let block = BlockDraft::new(first, "table").table(draft);
    edit(&mut store, Op::InsertBlock { parent: None, index: 0, block });
    let (eager, mut lazy) = twins(&store, &limits);
    assert_eq!(eager.snapshot().over_limit(first), Some("table cells"));
    // Reading the later table's row reads the earlier table to count.
    lazy.read_rows(TABLE, &[row(0)]);
    assert!(!lazy.table_pending(first));
    assert_eq!(lazy.snapshot().over_limit(first), Some("table cells"));
    assert_reads_as(&lazy, &eager, "");
}

#[test]
fn seeded_transactions_are_taken_and_refused_alike() {
    let mut refused = 0;
    for seed in 0..60 {
        refused += run(seed, 60).0;
    }
    // Seeds that once found a table flagged unlike a fresh load.
    for seed in [331, 397] {
        refused += run(seed, 80).0;
    }
    // The runs reach the limits, so refusals are compared too.
    assert!(refused > 30, "{refused} refused");
}
