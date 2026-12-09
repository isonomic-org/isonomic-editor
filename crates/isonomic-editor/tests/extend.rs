// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! An app's own block types through `Options::extensions`, behind the
//! `extend-preview` feature.
#![cfg(feature = "extend-preview")]

extern crate ui as gpui;

use isonomic_editor::extend::*;
use isonomic_editor::{Editor, Options};
use ui::TestAppContext;

struct Poll;

impl BlockSpec for Poll {
    fn name(&self) -> &'static str {
        "acme.poll"
    }

    fn schema(&self) -> BlockSchema {
        BlockSchema::new("acme.poll", ContentKind::Inline, ChildPolicy::None)
    }

    fn menu(&self) -> Vec<MenuEntry> {
        vec![MenuEntry {
            title: "Poll",
            keywords: &["vote"],
            kind: "acme.poll",
            props: Props::new(),
        }]
    }
}

fn knows_poll(editor: &Editor, cx: &mut TestAppContext) -> bool {
    cx.read(|cx| {
        let doc = editor.document(cx);
        doc.registry().is_known(&BlockKind::new("acme.poll"))
    })
}

#[ui::test]
fn an_editor_knows_the_apps_types_and_keeps_them_across_a_load(cx: &mut TestAppContext) {
    cx.update(isonomic_editor::init);
    let extensions = Extensions::new().block(Poll).build().unwrap();
    let options = Options::new(1).extensions(extensions.clone());
    assert_eq!(options.clone(), options, "options compare");
    let a = cx.update(|cx| Editor::from_markdown("hi\n", options.clone(), cx));
    assert!(knows_poll(&a, cx));
    let bytes = cx.read(|cx| a.save(cx)).unwrap();
    let b = cx
        .update(|cx| Editor::open(&bytes, Options::new(2).extensions(extensions.clone()), cx))
        .unwrap();
    assert!(knows_poll(&b, cx));
    cx.update(|cx| b.load(&bytes, 3, cx)).unwrap();
    assert!(knows_poll(&b, cx), "a load keeps the editor's types");
    let plain = cx.update(|cx| Editor::new(Options::new(4), cx));
    assert!(!knows_poll(&plain, cx), "without extensions, the standard set");
}

#[test]
fn a_bad_set_is_refused() {
    struct Bad;
    impl BlockSpec for Bad {
        fn name(&self) -> &'static str {
            "poll"
        }
        fn schema(&self) -> BlockSchema {
            BlockSchema::new("poll", ContentKind::Inline, ChildPolicy::None)
        }
    }
    assert_eq!(
        Extensions::new().block(Bad).build().err(),
        Some(RegisterError::Name("poll".into()))
    );
}
