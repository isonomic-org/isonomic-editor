// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Names, checked registration and total reads of properties (B23).

use std::sync::Arc;

use editor_model::names::{is_app_name, is_segment, is_standard_name};
use editor_model::*;

#[test]
fn names_follow_the_rule() {
    for good in ["acme.poll", "acme.poll.v2", "a.b.c.d", "a1_x.b_2"] {
        assert!(is_app_name(good), "{good}");
    }
    let long = format!("acme.{}", "x".repeat(33));
    let longest = format!("{0}.{0}.{1}", "x".repeat(30), "y".repeat(2));
    for bad in [
        "poll",
        "Acme.poll",
        "acme..poll",
        "acme.Poll",
        "1acme.poll",
        "acme.poll-x",
        "a.b.c.d.e",
        "isonomic.grid",
        "acme.",
        ".poll",
        long.as_str(),
    ] {
        assert!(!is_app_name(bad), "{bad}");
    }
    assert!(longest.len() <= 64 && is_app_name(&longest));
    assert!(is_standard_name("paragraph") && !is_standard_name("acme.poll"));
    assert!(is_segment("a") && !is_segment("") && !is_segment("_a"));
}

fn poll() -> BlockSchema {
    BlockSchema::new("acme.poll", ContentKind::Inline, ChildPolicy::None)
        .prop(
            PropDef::new("votes", PropType::Int, PropValue::Int(0))
                .rule(PropRule::Range { min: 0., max: 100. }),
        )
        .prop(
            PropDef::new("state", PropType::Text, PropValue::Text("open".into()))
                .rule(PropRule::OneOf(vec!["open".into(), "closed".into()])),
        )
}

#[test]
fn registration_names_the_first_fault_and_changes_nothing() {
    let mut registry = Registry::new();
    assert_eq!(registry.register(poll()), Ok(()));
    assert_eq!(registry.register(poll()), Err(RegisterError::Twice("acme.poll".into())));
    let bad_name = BlockSchema::new("Acme.Poll", ContentKind::Inline, ChildPolicy::Any);
    assert_eq!(registry.register(bad_name), Err(RegisterError::Name("Acme.Poll".into())));
    let bad_default = BlockSchema::new("acme.bad", ContentKind::Inline, ChildPolicy::Any).prop(
        PropDef::new("n", PropType::Int, PropValue::Int(7))
            .rule(PropRule::Range { min: 0., max: 5. }),
    );
    assert!(matches!(registry.register(bad_default), Err(RegisterError::Default { .. })));
    let mut zero = BlockSchema::new("acme.zero", ContentKind::Inline, ChildPolicy::Any);
    zero.version = 0;
    assert!(matches!(registry.register(zero), Err(RegisterError::Version(_))));
    let twice = BlockSchema::new("acme.twice", ContentKind::Inline, ChildPolicy::Any)
        .prop(PropDef::new("a", PropType::Bool, PropValue::Bool(false)))
        .prop(PropDef::new("a", PropType::Bool, PropValue::Bool(true)));
    assert!(matches!(registry.register(twice), Err(RegisterError::PropTwice { .. })));
    let reserved = BlockSchema::new("acme.dollar", ContentKind::Inline, ChildPolicy::Any)
        .prop(PropDef::new("$version", PropType::Int, PropValue::Int(1)));
    assert!(matches!(registry.register(reserved), Err(RegisterError::PropName { .. })));
    let mut many = BlockSchema::new("acme.many", ContentKind::Inline, ChildPolicy::Any);
    for n in 0..=MOST_DECLARED_PROPS {
        many = many.prop(PropDef::new(&format!("p{n}"), PropType::Bool, PropValue::Bool(false)));
    }
    assert!(matches!(registry.register(many), Err(RegisterError::TooManyProps(_))));
    for refused in ["Acme.Poll", "acme.bad", "acme.zero", "acme.twice", "acme.dollar", "acme.many"]
    {
        assert!(!registry.is_known(&BlockKind::new(refused)), "{refused}");
    }
}

#[test]
fn values_fit_their_definition() {
    let int = PropDef::new("n", PropType::Int, PropValue::Int(0))
        .rule(PropRule::Range { min: -1., max: 1. });
    assert!(int.fits(&PropValue::Int(1)) && !int.fits(&PropValue::Int(2)));
    assert!(!int.fits(&PropValue::Float(0.5)), "the type comes first");
    let text = PropDef::new("t", PropType::Text, PropValue::Text(String::new()))
        .rule(PropRule::MaxBytes(3));
    assert!(
        text.fits(&PropValue::Text("abc".into())) && !text.fits(&PropValue::Text("abcd".into()))
    );
    let list = PropDef::new("l", PropType::List, PropValue::List(vec![]))
        .rule(PropRule::Items { ty: PropType::Int, max: 2 });
    assert!(list.fits(&PropValue::List(vec![PropValue::Int(1)])));
    assert!(!list.fits(&PropValue::List(vec![PropValue::Text("x".into())])));
    assert!(!list.fits(&PropValue::List(vec![PropValue::Int(1); 3])));
    let float = PropDef::new("f", PropType::Float, PropValue::Float(0.))
        .rule(PropRule::Range { min: 0., max: 1. });
    assert!(float.fits(&PropValue::Float(0.5)));
    assert!(
        !float.fits(&PropValue::Float(f64::NAN)) && !float.fits(&PropValue::Float(f64::INFINITY))
    );
    let wrong = PropDef::new("w", PropType::Text, PropValue::Text(String::new()))
        .rule(PropRule::Range { min: 0., max: 1. });
    assert!(!wrong.fits(&PropValue::Text("x".into())), "a rule for another type never passes");
    let any = PropDef::new("a", PropType::Any, PropValue::Null);
    assert!(any.fits(&PropValue::Map(Props::new())));
}

#[test]
fn reads_are_total() {
    let mut registry = Registry::new();
    registry.register(poll()).unwrap();
    let mut doc = Document::new(Arc::new(registry));
    // Written as another app version or a damaged document could.
    let block = BlockDraft::new(BlockId(1), "acme.poll")
        .prop("votes", PropValue::Int(500))
        .prop("state", PropValue::Text("closed".into()))
        .prop("later", PropValue::Bool(true));
    doc.import(&Op::InsertBlock { parent: None, index: 0, block }).unwrap();
    let read = doc.block_ref(BlockId(1)).unwrap();
    assert_eq!(read.prop("votes"), Some(&PropValue::Int(0)), "out of range reads as the default");
    assert_eq!(read.prop("state"), Some(&PropValue::Text("closed".into())));
    assert_eq!(read.prop("later"), Some(&PropValue::Bool(true)), "undeclared reads as stored");
    assert_eq!(read.prop("missing"), None);
    assert_eq!(read.stored().get("votes"), Some(&PropValue::Int(500)), "stored as written");
    // A type nobody registered reads as stored.
    let other = BlockDraft::new(BlockId(2), "acme.other").prop("x", PropValue::Int(3));
    doc.import(&Op::InsertBlock { parent: None, index: 1, block: other }).unwrap();
    assert_eq!(doc.block_ref(BlockId(2)).unwrap().prop("x"), Some(&PropValue::Int(3)));
}

#[test]
fn enter_defaults_by_type_and_content_and_can_be_declared() {
    use editor_model::Enter;
    let mut registry = Registry::new();
    let schema = |kind: &str, content| BlockSchema::new(kind, content, ChildPolicy::Any);
    registry.register(schema(kinds::BULLETED, ContentKind::Inline)).unwrap();
    registry.register(schema("acme.note", ContentKind::Inline)).unwrap();
    registry.register(schema("acme.memo", ContentKind::Plain).enter(Enter::SameKind)).unwrap();
    registry.register(schema("acme.step", ContentKind::Inline).enter(Enter::SameKind)).unwrap();
    let enter = |kind: &str| registry.enter(&BlockKind::new(kind));
    assert_eq!(enter(kinds::BULLETED), Enter::SameKind);
    assert_eq!(enter("acme.note"), Enter::Paragraph);
    assert_eq!(enter("acme.memo"), Enter::LineBreak, "plain text always breaks the line");
    assert_eq!(enter("acme.step"), Enter::SameKind);
    assert_eq!(enter("acme.unregistered"), Enter::Paragraph);
}
