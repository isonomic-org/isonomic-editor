// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Seeded runs of two replicas holding two tables under small limits:
//! cells filled, typed into and cleared, rows and columns inserted,
//! removed and moved, blocks moved and removed, undo and redo, and
//! updates sent one way or both, here and elsewhere. After every step
//! each replica shows, flags and counts what a fresh load of its own
//! bytes gives, and the two end alike.

use editor_model::*;
use editor_store::Store;

use crate::support::*;

const SECOND: BlockId = BlockId(12);

const LIMITS: Limits = Limits {
    table_rows: 4,
    table_columns: 3,
    table_cells: 5,
    document_cells: 8,
    cell_text_bytes: 6,
    table_cell_objects: 12,
    ..Limits::DEFAULT
};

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

    fn pick<T: Copy>(&mut self, items: &[T]) -> Option<T> {
        if items.is_empty() { None } else { Some(items[self.below(items.len())]) }
    }
}

/// Two tables of 3 by 3, the first with five filled cells and the
/// second with four, opened by two replicas under `LIMITS`.
fn replicas() -> (Store, Store) {
    let mut store = store_with(1, 3, 3);
    for (r, c) in [(1, 1), (1, 2), (2, 0), (2, 1)] {
        edit(&mut store, write(key(r, c), 0..3, ""));
    }
    let mut draft = TableDraft::new(
        (0..3).map(|r| row(50 + r)).collect(),
        (0..3).map(|c| Column::new(col(50 + c))).collect(),
    );
    for (r, c) in [(0, 0), (0, 2), (1, 1), (2, 2)] {
        draft = draft.cell(CellKey::new(row(50 + r), col(50 + c)), InlineText::plain("b"));
    }
    let block = BlockDraft::new(SECOND, "table").table(draft);
    edit(&mut store, Op::InsertBlock { parent: None, index: 2, block });
    (open_under(&store, 1, &LIMITS), open_under(&store, 2, &LIMITS))
}

fn table_in(store: &Store, id: BlockId) -> Option<Table> {
    store.snapshot().get(id).and_then(|block| block.content.table().cloned())
}

/// One random edit, made here; a refused one changes nothing.
fn step(store: &mut Store, seq: &mut Seq, fresh: &mut u128, fill: &str) {
    let id = if seq.below(2) == 0 { TABLE } else { SECOND };
    *fresh += 1;
    let new = 10_000 + *fresh;
    let op = match (table_in(store, id), seq.below(14)) {
        (_, 12) => {
            store.undo();
            return;
        }
        (_, 13) => {
            store.redo();
            return;
        }
        (_, 11) if store.snapshot().contains(id) => {
            if seq.below(4) == 0 {
                Op::RemoveBlock { id }
            } else {
                Op::MoveBlock { id, parent: None, index: seq.below(3) }
            }
        }
        (None, _) | (_, 11) => return,
        (Some(t), n) => {
            let rows = t.rows().to_vec();
            let columns: Vec<ColumnId> = t.columns().iter().map(|c| c.id).collect();
            let cell = rows.first().and(columns.first()).map(|_| {
                CellKey::new(
                    seq.pick(&rows).unwrap_or(RowId(0)),
                    seq.pick(&columns).unwrap_or(ColumnId(0)),
                )
            });
            let len = |key: CellKey| t.cell(key).map_or(0, |text| text.len());
            match n {
                0..=2 => match cell {
                    Some(key) => Op::ReplaceCellText {
                        table: id,
                        cell: key,
                        range: 0..0,
                        with: InlineText::plain(fill),
                    },
                    None => return,
                },
                3 | 4 => match cell {
                    Some(key) => Op::ReplaceCellText {
                        table: id,
                        cell: key,
                        range: 0..len(key),
                        with: InlineText::new(),
                    },
                    None => return,
                },
                5 => Op::InsertRow { table: id, index: seq.below(rows.len() + 1), row: RowId(new) },
                6 => match seq.pick(&rows) {
                    Some(row) => Op::RemoveRow { table: id, row },
                    None => return,
                },
                7 => match seq.pick(&rows) {
                    Some(row) => Op::MoveRow { table: id, row, index: seq.below(rows.len()) },
                    None => return,
                },
                8 => Op::InsertColumn {
                    table: id,
                    index: seq.below(columns.len() + 1),
                    column: Column::new(ColumnId(new)),
                },
                9 => match seq.pick(&columns) {
                    Some(column) => Op::RemoveColumn { table: id, column },
                    None => return,
                },
                _ => match seq.pick(&columns) {
                    Some(column) => {
                        Op::MoveColumn { table: id, column, index: seq.below(columns.len()) }
                    }
                    None => return,
                },
            }
        }
    };
    let _ = store.apply(&tx(vec![op]), None);
}

fn send(from: &Store, to: &mut Store) {
    to.import(&from.export_since(&to.version()).unwrap()).unwrap();
}

/// What a fresh load of the replica's bytes gives once every cell is
/// read, in the rows the replica has read, counts included once it has
/// read them all.
#[track_caller]
fn check(store: &Store, seed: u64, at: usize) {
    let fresh = open_read(store, 97, &LIMITS);
    let place = format!("seed {seed}, step {at}");
    assert_reads_as(store, &fresh, &place);
    if !store.pending() {
        let (tables, total) = store.cell_counts();
        assert_eq!((&tables, total), (&fresh.cell_counts().0, fresh.cell_counts().1), "{place}");
        assert_eq!(tables.values().sum::<usize>(), total, "{place}");
    }
    assert!(store.snapshot().filled_cells() <= LIMITS.document_cells, "{place}");
}

/// Reads one row of a table, or a slice of what is left.
fn read_some(store: &mut Store, seq: &mut Seq) {
    let tables = [TABLE, SECOND];
    let Some(id) = seq.pick(&tables) else { return };
    if seq.below(2) == 0 {
        if let Some(row) = table_in(store, id).and_then(|t| seq.pick(t.rows())) {
            store.read_rows(id, &[row]);
        }
    } else {
        store.read_more(seq.below(4));
    }
}

pub fn run(seed: u64, steps: usize, fill: &str) {
    let mut seq = Seq(seed);
    let (mut a, mut b) = replicas();
    let mut fresh = 0;
    for at in 0..steps {
        match seq.below(12) {
            10 => {
                read_some(&mut a, &mut seq);
                check(&a, seed, at);
            }
            11 => {
                read_some(&mut b, &mut seq);
                check(&b, seed, at);
            }
            0..=3 => {
                step(&mut a, &mut seq, &mut fresh, fill);
                check(&a, seed, at);
            }
            4..=7 => {
                step(&mut b, &mut seq, &mut fresh, fill);
                check(&b, seed, at);
            }
            8 => {
                if seq.below(2) == 0 {
                    send(&a, &mut b);
                    check(&b, seed, at);
                } else {
                    send(&b, &mut a);
                    check(&a, seed, at);
                }
            }
            _ => {
                sync(&mut a, &mut b);
                check(&a, seed, at);
                check(&b, seed, at);
            }
        }
    }
    sync(&mut a, &mut b);
    sync(&mut a, &mut b);
    a.read_all();
    b.read_all();
    check(&a, seed, steps);
    check(&b, seed, steps);
    let (one, two) = (a.snapshot(), b.snapshot());
    assert_eq!(one.flat(), two.flat(), "seed {seed}: the replicas end alike");
    for id in one.flat() {
        assert_eq!(one.get(id), two.get(id), "seed {seed}, block {id}");
        assert_eq!(one.over_limit(id), two.over_limit(id), "seed {seed}, block {id}");
    }
}

#[test]
fn replicas_show_what_a_fresh_load_shows_after_every_step() {
    for seed in (0..160).chain([1057, 1670, 2014, 2563]) {
        run(seed, 60, "xy");
    }
    // Seeds that once failed, at their own length.
    for seed in [2014, 2563] {
        run(seed, 150, "xy");
    }
}

#[test]
fn replicas_filling_one_cell_at_once_past_its_limits_show_what_a_fresh_load_shows() {
    // Two fills of three bytes fit a cell of three; two made at once on
    // two replicas take it past its limit of six.
    for seed in 0..80 {
        run(seed, 60, "xyz");
    }
}
