// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Undo steps, counted in the store, for each command and key of a
//! table: each is one step, typing in a cell is a run that moving to
//! another cell ends, and undo gives back the selection the step
//! started from.

use editor_commands::*;
use editor_model::*;
use editor_store::Store;

use crate::support::TABLE;
use crate::support::*;

/// A store that holds the document of [`doc`], as no undo step, and the
/// selection.
struct Session {
    store: Store,
    selection: Selection,
}

impl Session {
    fn new(selection: Selection) -> Self {
        let mut store = Store::new(registry(), 9);
        let mut tx = Transaction::new(Intent::Command);
        tx.ops = doc().insert_ops();
        store.apply_unrecorded(&tx).expect("the first document");
        Self { store, selection }
    }

    fn doc(&self) -> Document {
        self.store.snapshot()
    }

    /// Applies what `make` gives for the snapshot and the selection.
    #[track_caller]
    fn run(
        &mut self,
        make: impl FnOnce(&Document, &Selection, &mut SeqIds) -> Option<Transaction>,
    ) {
        let doc = self.doc();
        let mut ids = SeqIds::new(self.store.replica() + 100);
        let tx = make(&doc, &self.selection, &mut ids).expect("a transaction");
        self.store.apply(&tx, Some(&self.selection)).expect("applied");
        if let Some(selection) = tx.selection {
            self.selection = selection;
        }
    }

    /// Undoes every step, and returns how many there were.
    fn steps(&mut self) -> usize {
        let mut count = 0;
        while self.store.undo().is_some() {
            count += 1;
        }
        count
    }
}

#[test]
fn each_table_command_is_one_undo_step() {
    let cases: Vec<(&str, Selection, PropValue)> = vec![
        ("table_insert", Selection::caret(BEFORE, 1), PropValue::Null),
        ("table_insert_rows", caret(key(0, 0), 0), args(&[("count", PropValue::Int(3))])),
        ("table_insert_columns", caret(key(0, 0), 0), args(&[("count", PropValue::Int(2))])),
        ("table_remove_rows", cells(&[0, 1], &[0]), PropValue::Null),
        ("table_remove_rows", cells(&[0, 1, 2], &[0]), PropValue::Null),
        ("table_remove_columns", cells(&[0], &[1, 2]), PropValue::Null),
        ("table_move_rows", cells(&[2, 0], &[0]), args(&[("to", PropValue::Int(1))])),
        ("table_move_columns", caret(key(0, 0), 0), args(&[("by", PropValue::Int(1))])),
        ("table_duplicate_rows", cells(&[0, 1], &[0]), PropValue::Null),
        ("table_duplicate_columns", cells(&[0], &[0, 2]), PropValue::Null),
        ("table_clear", cells(&[0, 1], &[0, 1, 2]), PropValue::Null),
        (
            "table_set_column",
            caret(key(0, 0), 0),
            args(&[("width", PropValue::Int(8)), ("align", PropValue::from("right"))]),
        ),
        ("table_next_cell", caret(key(2, 2), 0), PropValue::Null),
        ("table_cell_below", caret(key(2, 0), 0), PropValue::Null),
    ];
    for (name, selection, args) in cases {
        let mut session = Session::new(selection.clone());
        let before = session.doc();
        let was = before.insert_ops();
        let target = if name == "table_insert" { None } else { Some(TABLE) };
        let tx = run_on(&before, &selection, target, name, args).expect(name);
        session.store.apply(&tx, Some(&selection)).expect(name);
        assert_ne!(session.doc().insert_ops(), was, "{name} changed nothing");
        let undone = session.store.undo().expect(name);
        assert_eq!(undone.selection, Some(selection), "{name}: undo gives the selection back");
        assert_eq!(session.doc().insert_ops(), was, "{name}: one undo takes it all back");
        assert!(!session.store.can_undo(), "{name} was more than one step");
    }
}

#[test]
fn clearing_cells_and_a_mark_over_cells_are_one_step_each() {
    let selected = cells(&[0, 1, 2], &[0, 1]);
    let mut session = Session::new(selected.clone());
    session.run(|doc, selection, _| toggle_mark(doc, selection, MarkKind::Bold, None));
    session.run(|doc, selection, _| delete_selection(doc, selection));
    assert_eq!(session.doc().filled_cells(), 3);
    assert_eq!(session.steps(), 2);
    assert_eq!(session.doc().filled_cells(), 9);
}

#[test]
fn typing_in_a_cell_is_one_run_that_moving_to_another_cell_ends() {
    let mut session = Session::new(caret(key(0, 0), 3));
    for letter in ["a", "b", "c"] {
        session.run(|doc, selection, _| insert_text(doc, selection, letter, None));
    }
    assert_eq!(text(&session.doc(), key(0, 0)), "0.0abc");
    // Tab only moves the caret: no step of its own.
    session.run(|doc, selection, ids| table_next_cell(doc, selection, ids));
    for letter in ["x", "y"] {
        session.run(|doc, selection, _| insert_text(doc, selection, letter, None));
    }
    assert_eq!(text(&session.doc(), key(0, 1)), "0.1xy");
    session.run(|doc, selection, _| delete_backward(doc, selection, Unit::Grapheme));
    let undone = session.store.undo().expect("the delete");
    assert_eq!(undone.selection, Some(caret(key(0, 1), 5)));
    let undone = session.store.undo().expect("the second run");
    assert_eq!(undone.selection, Some(caret(key(0, 1), 3)), "where the run started");
    assert_eq!(text(&session.doc(), key(0, 1)), "0.1");
    assert_eq!(session.steps(), 1, "the first run is one step");
    assert_eq!(text(&session.doc(), key(0, 0)), "0.0");
}

#[test]
fn tab_in_the_last_cell_and_typing_after_it_are_two_steps() {
    let mut session = Session::new(caret(key(2, 2), 3));
    session.run(|doc, selection, ids| table_next_cell(doc, selection, ids));
    session.run(|doc, selection, _| insert_text(doc, selection, "new", None));
    let doc = session.doc();
    let new = *table(&doc).rows().last().unwrap();
    assert_eq!(text(&doc, CellKey::new(new, col(0))), "new");
    assert_eq!(session.steps(), 2);
    assert_eq!(table(&session.doc()).rows().len(), 3);
}

#[test]
fn enter_out_of_an_empty_last_row_is_one_step() {
    let mut session = Session::new(caret(key(2, 0), 3));
    session.run(|doc, selection, ids| table_cell_below(doc, selection, ids));
    session.run(|doc, selection, ids| table_cell_below(doc, selection, ids));
    assert_eq!(session.selection, Selection::caret(AFTER, 0));
    assert_eq!(table(&session.doc()).rows().len(), 3, "the row added is removed again");
    assert_eq!(session.steps(), 2);
}
