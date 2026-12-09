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
