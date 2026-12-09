// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a faulty or hostile replica can leave where a table's objects
//! should be: none of it makes the table fail to read, and no edit
//! replaces it.

use editor_model::*;
use loro::{ExportMode, LoroDoc, LoroMap, LoroText, LoroValue};

use crate::support::*;

/// A replica that writes straight to the replicated form.
struct Raw {
    doc: LoroDoc,
}

impl Raw {
    fn of(store: &editor_store::Store) -> Self {
        let doc = LoroDoc::new();
        doc.set_peer_id(77).unwrap();
        doc.import(&store.export_snapshot().unwrap()).unwrap();
        Self { doc }
    }

    /// The table block's map.
    fn table(&self) -> LoroMap {
        let tree = self.doc.get_tree("blocks");
        let id = TABLE.to_string();
        tree.nodes()
            .into_iter()
            .filter_map(|node| tree.get_meta(node).ok())
            .find(|meta| {
                matches!(meta.get("id"), Some(loro::ValueOrContainer::Value(LoroValue::String(s))) if *s == id)
            })
            .expect("the table's map")
    }

    fn cells(&self) -> LoroMap {
        self.table().ensure_mergeable_map("cells").unwrap()
    }

    fn send(&self, store: &mut editor_store::Store) -> Changes {
        self.doc.commit();
        store
            .import(
                &self
                    .doc
                    .export(ExportMode::updates(
                        &loro::VersionVector::decode(&store.version()).unwrap(),
                    ))
                    .unwrap(),
            )
            .unwrap()
    }
}

/// The 44 characters of a cell's key, as the replica holds them.
fn slot_key(key: CellKey) -> String {
    let b64 = |id: u128| {
        let mut out = String::new();
        let digits = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let bytes = id.to_be_bytes();
        for chunk in bytes.chunks(3) {
            let mut word = [0u8; 3];
            word[..chunk.len()].copy_from_slice(chunk);
            let n = u32::from_be_bytes([0, word[0], word[1], word[2]]);
            for at in 0..=chunk.len() {
                out.push(digits[(n >> (18 - 6 * at) & 63) as usize] as char);
            }
        }
        out
    };
    format!("{}{}", b64(key.row.0), b64(key.column.0))
}

#[test]
fn a_cell_key_holding_anything_else_is_held_back_and_takes_no_edit() {
    let mut store = store_with(1, 1, 3);
    edit(&mut store, Op::InsertRow { table: TABLE, index: 1, row: row(1) });
    let raw = Raw::of(&store);
    let cells = raw.cells();
    cells.insert(&slot_key(key(1, 0)), 42).unwrap();
    cells
        .insert_container(&slot_key(key(1, 1)), LoroText::new())
        .unwrap()
        .insert(0, "plain")
        .unwrap();
    cells.ensure_mergeable_map(&slot_key(key(1, 2))).unwrap().insert("x", 1).unwrap();
    raw.send(&mut store);
    let table = table(&store);
    for c in 0..3 {
        assert!(table.held_back(key(1, c)), "column {c}");
        assert_eq!(table.cell(key(1, c)), None);
        let version = store.version();
        assert!(store.apply(&tx(vec![write(key(1, c), 0..0, "x")]), None).is_err());
        assert_eq!(store.version(), version);
    }
    // What the key holds is untouched; other cells are edited as before.
    let again = Raw::of(&store);
    assert_eq!(
        again.cells().get(&slot_key(key(1, 0))).map(|v| v.into_value().ok()),
        Some(Some(LoroValue::I64(42)))
    );
    edit(&mut store, write(key(0, 0), 0..0, "still "));
    assert_eq!(text(&store, key(0, 0)), "still 0.0");
    assert_reopens(&store);
}

#[test]
fn a_table_that_holds_the_reserved_property_reads_as_an_unknown_block() {
    let mut store = store_with(1, 2, 2);
    let raw = Raw::of(&store);
    raw.table().insert("p:$table", "{}").unwrap();
    raw.send(&mut store);
    let block = store.snapshot().get(TABLE).unwrap().clone();
    assert_eq!(block.content, Content::None);
    assert_eq!(store.snapshot().filled_cells(), 0);
    assert!(store.apply(&tx(vec![write(key(0, 0), 0..0, "x")]), None).is_err());
    assert_reopens(&store);
    // Without it, the table is back as the replica holds it.
    raw.table().delete("p:$table").unwrap();
    raw.send(&mut store);
    assert_eq!(text(&store, key(1, 1)), "1.1");
}

#[test]
fn damaged_lists_and_settings_read_by_the_rules() {
    let mut store = store_with(1, 2, 2);
    let raw = Raw::of(&store);
    let meta = raw.table();
    let rows = meta.ensure_mergeable_movable_list("rows").unwrap();
    rows.push(5).unwrap();
    rows.push("not an id").unwrap();
    rows.insert(0, slot_key(key(1, 0))[..22].to_owned()).unwrap();
    meta.insert(&format!("col:{}:width", &slot_key(key(0, 0))[22..]), 99.0).unwrap();
    meta.insert(&format!("col:{}:align", &slot_key(key(0, 1))[22..]), "sideways").unwrap();
    raw.send(&mut store);
    let read = table(&store);
    assert_eq!(read.rows(), &[row(1), row(0)]);
    assert_eq!(read.columns(), &[Column::new(col(0)), Column::new(col(1))]);
    assert_reopens(&store);
    // Edits keep to the rows the model sees.
    edit(&mut store, Op::MoveRow { table: TABLE, row: row(1), index: 1 });
    edit(&mut store, Op::InsertRow { table: TABLE, index: 1, row: row(2) });
    assert_eq!(table(&store).rows(), &[row(0), row(2), row(1)]);
    assert_reopens(&store);
}

#[test]
fn a_table_block_without_its_objects_reads_empty_and_gets_them_on_its_first_edit() {
    let mut store = store_with(1, 1, 1);
    let raw = Raw::of(&store);
    let tree = raw.doc.get_tree("blocks");
    let node = tree.create(loro::TreeParentId::Root).unwrap();
    let meta = tree.get_meta(node).unwrap();
    meta.insert("id", BlockId(50).to_string()).unwrap();
    meta.insert("kind", "table").unwrap();
    meta.insert_container("text", LoroText::new()).unwrap();
    raw.send(&mut store);
    let bare = BlockId(50);
    let empty = store.snapshot().get(bare).and_then(|b| b.content.table().cloned()).unwrap();
    assert!(empty.rows().is_empty());
    edit(&mut store, Op::InsertRow { table: bare, index: 0, row: row(0) });
    edit(&mut store, Op::InsertColumn { table: bare, index: 0, column: Column::new(col(0)) });
    edit(
        &mut store,
        Op::ReplaceCellText {
            table: bare,
            cell: key(0, 0),
            range: 0..0,
            with: InlineText::plain("hi"),
        },
    );
    assert_reopens(&store);
    // Undo takes back the edits and keeps the objects they needed.
    for _ in 0..3 {
        store.undo().unwrap();
    }
    let undone = store.snapshot().get(bare).and_then(|b| b.content.table().cloned()).unwrap();
    assert!(undone.rows().is_empty() && undone.filled() == 0);
    assert_reopens(&store);
}

#[test]
fn a_block_whose_type_becomes_a_table_past_the_cell_objects_stays_out() {
    let limits = Limits { table_cell_objects: 1, ..Limits::DEFAULT };
    let store = store_with(1, 2, 2);
    let raw = Raw::of(&store);
    raw.table().insert("kind", kinds::PARAGRAPH).unwrap();
    raw.doc.commit();
    let bytes = raw.doc.export(ExportMode::Snapshot).unwrap();
    let mut b =
        editor_store::Store::open_with_limits(registry(), 2, &bytes, limits.clone()).unwrap();
    assert!(b.snapshot().get(TABLE).is_some_and(|block| block.content.table().is_none()));
    raw.table().insert("kind", "table").unwrap();
    raw.send(&mut b);
    assert!(!b.snapshot().contains(TABLE), "four cell objects, past twice the limit");
    assert_fresh_under(&b, &limits);
}
