// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use editor_model::{Intent, Op, PropValue, Selection, Transaction};
use editor_qa::{Session, fingerprint};

fn set_level(session: &mut Session, level: i64) -> bool {
    let id = session.doc().root()[0];
    let tx = Transaction::new(Intent::Command).op(Op::SetProp {
        id,
        key: "level".into(),
        value: Some(PropValue::Int(level)),
    });
    session.store.apply(&tx, None).is_ok()
}

fn level(session: &Session) -> Option<PropValue> {
    let doc = session.doc();
    doc.get(doc.root()[0]).unwrap().props.get("level").cloned()
}

/// A change that changes nothing (a property set to the value it has)
/// records no undo step, so each undo takes back one real step and the
/// history ends where the real steps end.
#[test]
fn a_change_that_changes_nothing_keeps_undo_in_step() {
    let mut session = Session::new(1);
    session.type_text("hello");
    assert!(set_level(&mut session, 2));
    assert!(set_level(&mut session, 2));
    let id = session.doc().root()[0];
    assert!(session.undo());
    assert_eq!(level(&session), None, "the first undo takes back the real change");
    assert_eq!(session.doc().get(id).unwrap().content.text(), "hello");
    assert!(session.undo());
    assert_eq!(session.doc().get(id).unwrap().content.text(), "");
    assert!(!session.store.can_undo(), "a step was left over for the change that changed nothing");
    assert!(session.redo());
    assert!(session.redo());
    assert_eq!(level(&session), Some(PropValue::Int(2)));
    assert!(!session.store.can_redo());
}

/// A change that changes nothing keeps the redo history: there was no
/// edit to make it stale.
#[test]
fn a_change_that_changes_nothing_keeps_redo() {
    let mut session = Session::new(1);
    session.type_text("hello");
    assert!(set_level(&mut session, 2));
    assert!(set_level(&mut session, 3));
    assert!(session.undo());
    assert_eq!(level(&session), Some(PropValue::Int(2)));
    assert!(set_level(&mut session, 2));
    assert!(session.store.can_redo(), "a change that changed nothing cleared the redo history");
    assert!(session.redo());
    assert_eq!(level(&session), Some(PropValue::Int(3)));
}

/// Typing, a no-op change, then undo all and redo all ends where it
/// started.
#[test]
fn redo_after_a_no_op_step_restores_everything() {
    let mut session = Session::new(1);
    session.type_text("abc");
    assert!(set_level(&mut session, 1));
    assert!(set_level(&mut session, 1));
    session.type_text(" def");
    let end = fingerprint(&session.doc());
    while session.undo() {}
    while session.redo() {}
    assert_eq!(fingerprint(&session.doc()), end);
}

/// A transaction refused part way through rolls back only itself.
#[test]
fn a_refused_transaction_rolls_back_only_itself() {
    let mut session = Session::new(1);
    session.type_text("kept");
    let id = session.doc().root()[0];
    let before = fingerprint(&session.doc());
    let tx = Transaction::new(Intent::Command)
        .op(Op::ReplaceText { id, range: 0..0, with: editor_model::InlineText::plain("x") })
        .op(Op::RemoveBlock { id: editor_model::BlockId(12345) });
    assert!(session.store.apply(&tx, Some(&Selection::caret(id, 0))).is_err());
    assert_eq!(fingerprint(&session.doc()), before);
    assert!(session.undo());
    assert_eq!(session.doc().get(id).unwrap().content.text(), "");
}

/// A refused transaction whose first operation reached the replicated
/// document as nothing (a property set to its own value) must not undo
/// the step before it.
#[test]
fn a_refused_transaction_after_a_no_op_keeps_the_step_before() {
    let mut session = Session::new(1);
    assert!(set_level(&mut session, 3));
    session.type_text("kept");
    let before = fingerprint(&session.doc());
    let id = session.doc().root()[0];
    let tx = Transaction::new(Intent::Command)
        .op(Op::SetProp { id, key: "level".into(), value: Some(PropValue::Int(3)) })
        .op(Op::RemoveBlock { id: editor_model::BlockId(12345) });
    assert!(session.store.apply(&tx, None).is_err());
    assert_eq!(fingerprint(&session.doc()), before, "the refusal undid the typing before it");
}

/// A float property reads back from saved bytes unchanged.
#[test]
fn a_float_property_survives_a_round_trip() {
    let mut session = Session::new(1);
    let id = session.doc().root()[0];
    let tx = Transaction::new(Intent::Command).op(Op::SetProp {
        id,
        key: "ratio".into(),
        value: Some(PropValue::Float(0.25)),
    });
    session.store.apply(&tx, None).unwrap();
    let back = editor_qa::reopened(&session.store, 2);
    assert_eq!(fingerprint(&back), fingerprint(&session.doc()));
}
