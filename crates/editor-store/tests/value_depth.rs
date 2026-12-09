// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A property, tune or atom attribute that another replica nested past
//! this one's limit: the block comes in without it, with all its text,
//! flagged, and the same bytes always make the same document.

mod common;

use common::*;
use editor_model::*;
use editor_store::Store;

const NESTING: &str = "value nesting";

/// Lists nested `levels` deep, around a number.
fn deep(levels: usize) -> PropValue {
    (0..levels).fold(PropValue::Int(1), |value, _| PropValue::List(vec![value]))
}

fn set(id: BlockId, key: &str, value: PropValue) -> Op {
    Op::SetProp { id, key: key.into(), value: Some(value) }
}

/// "ab", a mention whose `deep` attribute nests `levels` deep, "cd".
fn mention(levels: usize) -> InlineText {
    let attrs = Props::from([("deep".to_owned(), deep(levels)), ("n".to_owned(), 1.into())]);
    let mut text = InlineText::plain("abcd");
    let atom = InlineText::atom(Atom { kind: "mention".into(), attrs }, Marks::default());
    text.replace(2..2, &atom).unwrap();
    text
}

/// A replica whose limit lets values nest 100 deep, holding block `a`
/// with a property and an atom attribute nested 100 deep, and two
/// replicas with the default limits that took it in, one by updates
/// and one from the whole document.
fn trio() -> (Store, Store, Store, BlockId) {
    let wide = Limits { value_depth: 100, ..Limits::default() };
    let mut big = Store::with_limits(registry(), 1, wide);
    let a = big.ids().next_id();
    let block = para(a, "").text(mention(100)).prop("deep", deep(100)).prop("ok", 1);
    big.apply(&tx(vec![Op::InsertBlock { parent: None, index: 0, block }]), None).unwrap();
    let mut follows = Store::new(registry(), 2);
    follows.import(&big.export_since(&follows.version()).unwrap()).unwrap();
    let mut loads = Store::new(registry(), 3);
    loads.import(&big.export_snapshot().unwrap()).unwrap();
    (big, follows, loads, a)
}

fn keys(props: &Props) -> Vec<&str> {
    props.keys().map(String::as_str).collect()
}

fn attrs(store: &Store, id: BlockId) -> Props {
    let snapshot = store.snapshot();
    let Content::Inline(inline) = &snapshot.get(id).unwrap().content else { panic!("no text") };
    inline.runs().iter().find_map(|run| run.atom.clone()).unwrap().attrs
}

#[test]
fn a_value_nested_too_deep_is_left_out_and_the_replicas_agree() {
    let (mut big, mut follows, loads, a) = trio();
    for store in [&follows, &loads] {
        let snapshot = store.snapshot();
        let block = snapshot.get(a).unwrap();
        assert_eq!(block.content.text(), mention(1).text());
        assert_eq!(keys(&block.props), ["ok"]);
        assert_eq!(keys(&attrs(store, a)), ["n"]);
        assert_eq!(snapshot.over_limit(a), Some(NESTING));
        assert_matches_limits(store, &Limits::default());
    }
    assert_same(&follows.snapshot(), &loads.snapshot());

    // Typing in the block works and reaches the other replica, which
    // still holds the value.
    follows.apply(&tx(vec![replace(a, 0..0, "+")]), None).unwrap();
    sync(&mut big, &mut follows);
    assert!(text(&big, a).starts_with("+ab"));
    assert_eq!(big.snapshot().get(a).unwrap().props["deep"], deep(100));
    assert_matches_limits(&follows, &Limits::default());
    // Setting such a value here is refused and changes nothing.
    let version = follows.version();
    assert!(follows.apply(&tx(vec![set(a, "other", deep(65))]), None).is_err());
    assert_eq!(follows.version(), version);

    // Once the other replica brings the value within the limit, it
    // comes in, and the flag goes.
    big.apply(&tx(vec![set(a, "deep", deep(64))]), None).unwrap();
    big.apply(&tx(vec![Op::ReplaceText { id: a, range: 3..6, with: mention(3) }]), None).unwrap();
    sync(&mut big, &mut follows);
    let snapshot = follows.snapshot();
    assert_eq!(snapshot.get(a).unwrap().props["deep"], deep(64));
    assert_eq!(keys(&attrs(&follows, a)), ["deep", "n"]);
    assert_eq!(snapshot.over_limit(a), None);
    assert_matches_limits(&follows, &Limits::default());
    // And when it goes past again, it goes out again.
    big.apply(&tx(vec![set(a, "deep", deep(65))]), None).unwrap();
    sync(&mut big, &mut follows);
    assert_eq!(keys(&follows.snapshot().get(a).unwrap().props), ["ok"]);
    assert_eq!(follows.snapshot().over_limit(a), Some(NESTING));
    assert_matches_limits(&follows, &Limits::default());
}
