// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! An app's block specs join the standard set (B23): checked when the
//! set is made, then giving the registry and the insert menu.

use editor_blocks::{BlockSpec, MenuEntry, Specs};
use editor_model::*;

struct Note {
    name: &'static str,
    menu_kind: &'static str,
}

impl BlockSpec for Note {
    fn name(&self) -> &'static str {
        self.name
    }

    fn schema(&self) -> BlockSchema {
        BlockSchema::new(self.name, ContentKind::Inline, ChildPolicy::None).prop(PropDef::new(
            "tone",
            PropType::Text,
            PropValue::Text("calm".into()),
        ))
    }

    fn menu(&self) -> Vec<MenuEntry> {
        vec![MenuEntry {
            title: "Sticky note",
            keywords: &["memo"],
            kind: self.menu_kind,
            props: Props::new(),
        }]
    }
}

fn note(name: &'static str) -> Box<dyn BlockSpec> {
    Box::new(Note { name, menu_kind: name })
}

#[test]
fn an_app_type_is_registered_and_offered() {
    let specs = Specs::with(vec![note("acme.note")]).expect("a good set");
    let registry = specs.registry();
    assert!(registry.is_known(&BlockKind::new("acme.note")));
    assert!(registry.is_known(&BlockKind::new(kinds::PARAGRAPH)), "the standard set stays");
    let found = specs.search("sticky");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].kind, "acme.note");
    assert_eq!(specs.search("memo")[0].kind, "acme.note");
    assert!(Specs::standard().search("sticky").is_empty());
}

#[test]
fn a_bad_set_names_its_first_fault() {
    let standard_name = Specs::with(vec![note("note")]);
    assert_eq!(standard_name.err(), Some(RegisterError::Name("note".into())));
    let reserved = Specs::with(vec![note("isonomic.note")]);
    assert_eq!(reserved.err(), Some(RegisterError::Name("isonomic.note".into())));
    let twice = Specs::with(vec![note("acme.note"), note("acme.note")]);
    assert_eq!(twice.err(), Some(RegisterError::Twice("acme.note".into())));
    let other =
        Specs::with(vec![Box::new(Note { name: "acme.note", menu_kind: kinds::PARAGRAPH })]);
    assert_eq!(other.err(), Some(RegisterError::Menu("acme.note".into())));
}

/// A type whose input rules are `rules`, as `(prefix, kind)`.
struct Ruled(&'static str, Vec<(&'static str, &'static str)>);

impl BlockSpec for Ruled {
    fn name(&self) -> &'static str {
        self.0
    }

    fn schema(&self) -> BlockSchema {
        BlockSchema::new(self.0, ContentKind::Inline, ChildPolicy::None)
    }

    fn rules(&self) -> Vec<editor_commands::InputRule> {
        self.1.iter().map(|(prefix, kind)| editor_commands::InputRule::new(*prefix, kind)).collect()
    }
}

#[test]
fn input_rules_are_checked_and_kept() {
    let ruled = |name, rules| Box::new(Ruled(name, rules)) as Box<dyn BlockSpec>;
    let specs = Specs::with(vec![ruled("acme.a", vec![("!! ", "acme.a")])]).unwrap();
    assert_eq!(specs.rules().len(), 1);
    assert!(Specs::standard().rules().is_empty());
    let refused = |specs: Vec<Box<dyn BlockSpec>>| Specs::with(specs).err();
    let rule = |kind: &str| Some(RegisterError::Rule(kind.into()));
    assert_eq!(refused(vec![ruled("acme.a", vec![("!! ", "paragraph")])]), rule("acme.a"));
    assert_eq!(refused(vec![ruled("acme.a", vec![("# ", "acme.a")])]), rule("acme.a"));
    assert_eq!(refused(vec![ruled("acme.a", vec![("", "acme.a")])]), rule("acme.a"));
    let long = "x".repeat(editor_commands::MOST_PREFIX_BYTES + 1).leak();
    assert_eq!(refused(vec![ruled("acme.a", vec![(long, "acme.a")])]), rule("acme.a"));
    let two =
        vec![ruled("acme.a", vec![("!! ", "acme.a")]), ruled("acme.b", vec![("!! ", "acme.b")])];
    assert_eq!(refused(two), rule("acme.b"));
    // A prefix that starts another, or that another starts, would hide
    // it: `#` before `# `, `!` before `!! `.
    for hides in ["#", "-", "1", "[", ">", "`", "# x"] {
        let refusal = refused(vec![ruled("acme.a", vec![(hides, "acme.a")])]);
        assert_eq!(refusal, rule("acme.a"), "{hides}");
    }
    let nested =
        vec![ruled("acme.a", vec![("!! ", "acme.a")]), ruled("acme.b", vec![("!", "acme.b")])];
    assert_eq!(refused(nested), rule("acme.b"));
    let many = vec![("!", "acme.a"); editor_commands::MOST_RULES + 1];
    assert_eq!(refused(vec![ruled("acme.a", many)]), rule("acme.a"));
}
