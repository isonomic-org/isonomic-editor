// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Registered tunes (B23): the standard ones come with the standard
//! set; an app's are checked when the set is made; a write of a
//! registered tune is checked against its definition and against the
//! types that take it; a tune nobody registered is kept as it is.

use editor_blocks::{BACKGROUND_TUNE, BlockSpec, Specs, standard_registry};
use editor_commands as cmd;
use std::sync::Arc;

use editor_model::*;

const CARD: &str = "acme.card";
const PLAIN: &str = "acme.plain";
const STATUS: &str = "acme.status";
const PINNED: &str = "acme.pinned";

struct Type(&'static str, TunePolicy);

impl BlockSpec for Type {
    fn name(&self) -> &'static str {
        self.0
    }

    fn schema(&self) -> BlockSchema {
        BlockSchema::new(self.0, ContentKind::Inline, ChildPolicy::Any).tunes(self.1.clone())
    }
}

fn status() -> TuneDef {
    TuneDef::new(STATUS, "Status", PropType::Text, PropValue::Text("open".into()))
        .choice("open", "Open")
        .choice("done", "Done")
}

fn pinned() -> TuneDef {
    TuneDef::new(PINNED, "Pinned", PropType::Bool, PropValue::Bool(false))
}

fn specs() -> Specs {
    let only = TunePolicy::Only(vec![STATUS.into()]);
    Specs::with_tunes(
        vec![Box::new(Type(CARD, TunePolicy::All)), Box::new(Type(PLAIN, only))],
        vec![status(), pinned()],
    )
    .unwrap()
}

#[test]
fn the_standard_tunes_are_registered_and_an_apps_are_checked() {
    let names: Vec<String> =
        standard_registry().tunes().iter().map(|t| t.name().to_owned()).collect();
    assert_eq!(names, ["align", "background"]);
    let registry = specs().registry();
    assert!(registry.tune(STATUS).is_some() && registry.tune(PINNED).is_some());
    let refused = |tunes| Specs::with_tunes(Vec::new(), tunes).err();
    let tune = |name: &str| Some(RegisterError::Tune(name.into()));
    // Not an app's name, twice, a default or a choice that does not fit.
    let bare = TuneDef::new("status", "S", PropType::Bool, PropValue::Bool(false));
    assert_eq!(refused(vec![bare]), tune("status"));
    assert_eq!(refused(vec![status(), status()]), tune(STATUS));
    let bad_default = TuneDef::new(PINNED, "P", PropType::Bool, PropValue::Int(1));
    assert_eq!(refused(vec![bad_default]), tune(PINNED));
    let bad_choice = pinned().choice(3_i64, "Three");
    assert_eq!(refused(vec![bad_choice]), tune(PINNED));
}

#[test]
fn a_tune_is_written_only_as_its_definition_and_the_type_allow() {
    let specs = specs();
    let mut doc = Document::new(specs.registry());
    for (index, (id, kind)) in [(BlockId(1), CARD), (BlockId(2), PLAIN)].into_iter().enumerate() {
        let block = BlockDraft::new(id, kind).text(InlineText::plain("x"));
        doc.apply(&Op::InsertBlock { parent: None, index, block }).unwrap();
    }
    let set =
        |id, key: &str, value: PropValue| Op::SetTune { id, key: key.into(), value: Some(value) };
    let text = |value: &str| PropValue::Text(value.into());
    assert!(doc.apply(&set(BlockId(1), STATUS, text("done"))).is_ok());
    assert_eq!(
        doc.apply(&set(BlockId(1), STATUS, text("lost"))),
        Err(ModelError::Unfit(STATUS.into()))
    );
    assert!(doc.apply(&set(BlockId(1), PINNED, PropValue::Bool(true))).is_ok());
    // The plain type takes the status only.
    assert!(doc.apply(&set(BlockId(2), STATUS, text("open"))).is_ok());
    assert_eq!(
        doc.apply(&set(BlockId(2), PINNED, PropValue::Bool(true))),
        Err(ModelError::Unfit(PINNED.into()))
    );
    assert_eq!(
        doc.apply(&set(BlockId(2), BACKGROUND_TUNE, text("blue"))),
        Err(ModelError::Unfit(BACKGROUND_TUNE.into()))
    );
    // A standard tune to a value that is not one of its choices.
    assert_eq!(
        doc.apply(&set(BlockId(1), BACKGROUND_TUNE, text("plaid"))),
        Err(ModelError::Unfit(BACKGROUND_TUNE.into()))
    );
    // Clearing is always allowed; a tune nobody registered is kept.
    let clear = Op::SetTune { id: BlockId(2), key: PINNED.into(), value: None };
    assert!(doc.apply(&clear).is_ok());
    assert!(doc.apply(&set(BlockId(2), "acme.other", text("any"))).is_ok());
    // The command over a selection, as the block menu runs it.
    let tx = cmd::set_tune(&doc, &Selection::Blocks(vec![BlockId(1)]), STATUS, Some(text("open")));
    assert!(tx.is_some());
}

#[test]
fn a_tune_is_set_synced_and_undone() {
    use editor_store::Store;
    let specs = specs();
    let mut a = Store::new(specs.registry(), 1);
    let id = a.ids().next_id();
    let block = BlockDraft::new(id, CARD).text(InlineText::plain("x"));
    let insert =
        Transaction::new(Intent::Command).op(Op::InsertBlock { parent: None, index: 0, block });
    a.apply(&insert, None).unwrap();
    let mut b = Store::open(specs.registry(), 2, &a.export_snapshot().unwrap()).unwrap();
    let set = |value: Option<PropValue>| {
        Transaction::new(Intent::Command).op(Op::SetTune { id, key: STATUS.into(), value })
    };
    let tune = |store: &Store| store.snapshot().get(id)?.tunes.get(STATUS).cloned();
    let done = Some(PropValue::Text("done".into()));
    let before = b.version();
    a.apply(&set(done.clone()), None).unwrap();
    b.import(&a.export_since(&before).unwrap()).unwrap();
    assert_eq!(tune(&b), done, "synced");
    let before = b.version();
    a.undo().unwrap();
    assert_eq!(tune(&a), None, "undone");
    b.import(&a.export_since(&before).unwrap()).unwrap();
    assert_eq!(tune(&b), None, "the undo synced");

    // From elsewhere, a value that does not fit is kept, not refused.
    let mut remote = Document::new(Arc::new(Registry::new()));
    let odd = BlockDraft::new(BlockId(77), PLAIN);
    remote.apply(&Op::InsertBlock { parent: None, index: 0, block: odd }).unwrap();
    remote
        .apply(&Op::SetTune { id: BlockId(77), key: PINNED.into(), value: Some(PropValue::Int(3)) })
        .unwrap();
    let fragment = remote;
    let mut ids = SeqIds::new(9);
    let doc = a.snapshot();
    let at = Selection::caret(id, 0);
    let tx = cmd::insert_fragment(&doc, &at, &fragment, &mut ids).expect("a paste");
    a.apply(&tx, None).expect("kept as it came");
}

#[test]
fn a_switch_whose_default_is_on_turns_off_and_a_mixed_selection_is_refused_whole() {
    use editor_store::Store;
    let specs = Specs::with_tunes(
        vec![Box::new(Type(CARD, TunePolicy::All)), Box::new(Type(PLAIN, TunePolicy::None))],
        vec![TuneDef::new(PINNED, "Pinned", PropType::Bool, PropValue::Bool(true))],
    )
    .unwrap();
    let mut store = Store::new(specs.registry(), 1);
    for (index, (id, kind)) in [(BlockId(1), CARD), (BlockId(2), PLAIN)].into_iter().enumerate() {
        let block = BlockDraft::new(id, kind).text(InlineText::plain("x"));
        let tx =
            Transaction::new(Intent::Command).op(Op::InsertBlock { parent: None, index, block });
        store.apply(&tx, None).unwrap();
    }
    let pinned =
        |store: &Store, id| store.snapshot().get(id).and_then(|b| b.tunes.get(PINNED).cloned());
    let off = Some(PropValue::Bool(false));
    let doc = store.snapshot();
    let tx =
        cmd::set_tune(&doc, &Selection::Blocks(vec![BlockId(1)]), PINNED, off.clone()).unwrap();
    store.apply(&tx, None).unwrap();
    assert_eq!(pinned(&store, BlockId(1)), off);
    // One block takes it, one does not: the whole transaction is
    // refused, and neither block changes.
    let both = Selection::Blocks(vec![BlockId(1), BlockId(2)]);
    let doc = store.snapshot();
    let tx =
        cmd::set_tune(&doc, &both, PINNED, Some(PropValue::Bool(true))).expect("a transaction");
    assert!(store.apply(&tx, None).is_err());
    assert_eq!(pinned(&store, BlockId(1)), off);
    assert_eq!(pinned(&store, BlockId(2)), None);
}

#[test]
fn a_tune_the_menu_could_not_set_is_refused() {
    let free = TuneDef::new("acme.note", "Note", PropType::Text, PropValue::Text(String::new()));
    assert_eq!(
        Specs::with_tunes(Vec::new(), vec![free]).err(),
        Some(RegisterError::Tune("acme.note".into()))
    );
}
