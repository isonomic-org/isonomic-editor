// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! An app's own block types through `Options::extensions`.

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
        vec![MenuEntry::new("Poll", &["vote"], "acme.poll")]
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

struct Board;

impl EmbedView for Board {
    fn render(&self, embed: &EmbedCx<'_>, _: &mut ui::Window, _: &mut ui::App) -> ui::AnyElement {
        ui::IntoElement::into_any_element(embed.reference().to_owned())
    }
}

#[test]
fn an_engine_is_named_soundly_and_once() {
    assert!(Extensions::new().embed("board", "Board", Board).build().is_ok());
    assert!(Extensions::new().embed("acme.board", "Board", Board).build().is_ok());
    for bad in ["", "A board", "embed/board"] {
        let refused = Extensions::new().embed(bad, "Board", Board).build();
        assert_eq!(refused.err(), Some(ExtendError::Embed(bad.into())));
    }
    let twice =
        Extensions::new().embed("board", "Board", Board).embed("board", "Again", Board).build();
    assert_eq!(twice.err(), Some(ExtendError::Embed("board".into())));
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
        Some(ExtendError::Block(RegisterError::Name("poll".into())))
    );
}

/// A block without text whose view panics while `failing` says so.
struct Gauge;

impl BlockSpec for Gauge {
    fn name(&self) -> &'static str {
        "acme.gauge"
    }

    fn schema(&self) -> BlockSchema {
        BlockSchema::new("acme.gauge", ContentKind::None, ChildPolicy::None)
    }
}

struct GaugeView {
    failing: std::rc::Rc<std::cell::Cell<bool>>,
}

impl BlockView for GaugeView {
    fn render(&self, _: &BlockCx<'_>, _: &mut ui::Window, _: &mut ui::App) -> ui::AnyElement {
        if self.failing.get() {
            panic!("the gauge's view fails on purpose");
        }
        ui::IntoElement::into_any_element(ui::div())
    }
}

struct Host {
    editor: Editor,
}

impl ui::Render for Host {
    fn render(&mut self, _: &mut ui::Window, cx: &mut ui::Context<Self>) -> impl ui::IntoElement {
        self.editor.element(cx)
    }
}

const GAUGE_DOC: &str = concat!(
    "first\n\n",
    "```isonomic:acme.gauge\n",
    r#"{"children":[],"content":null,"id":"0000000000000000000000000000000a","props":{},"tunes":{},"type":"acme.gauge"}"#,
    "\n```\n",
);

#[ui::test]
fn a_view_that_panics_is_reported_and_its_type_resumed(cx: &mut TestAppContext) {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    cx.update(isonomic_editor::init);
    let failing = Rc::new(Cell::new(true));
    let extensions = Extensions::new()
        .block_with_view(Gauge, GaugeView { failing: failing.clone() })
        .clock(ManualClock::new())
        .build()
        .unwrap();
    let options = Options::new(1).extensions(extensions);
    let editor = cx.update(|cx| Editor::from_markdown(GAUGE_DOC, options, cx));
    let heard: Rc<RefCell<Vec<isonomic_editor::Change>>> = Rc::default();
    let log = heard.clone();
    let _sub = cx.update(|cx| {
        editor.subscribe(cx, move |_, change, _| log.borrow_mut().push(change.clone()))
    });
    let (_host, vcx) = cx.add_window_view(|_, _| Host { editor: editor.clone() });
    let draw = |vcx: &mut ui::VisualTestContext| {
        vcx.run_until_parked();
        vcx.update(|window, cx| window.draw(cx).clear(cx));
        vcx.run_until_parked();
    };
    draw(vcx);
    let faults = vcx.read(|cx| editor.faults(cx));
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert_eq!((faults[0].kind.as_str(), faults[0].fault), ("acme.gauge", FaultKind::Panicked));
    assert!(heard.borrow().contains(&isonomic_editor::Change::Faulted(faults[0].clone())));
    assert!(!vcx.read(|cx| editor.is_suspended("acme.gauge", cx)), "one panic does not suspend");

    // The editor keeps working, and the block is kept whole.
    let first = vcx.read(|cx| editor.document(cx).root()[0]);
    let caret = isonomic_editor::model::Selection::caret(first, "first".len());
    vcx.update(|_, cx| editor.select(caret, cx));
    let typed = isonomic_editor::Command::InsertText("!".into());
    assert!(vcx.update(|_, cx| editor.run(typed, cx)));
    let markdown = vcx.read(|cx| editor.markdown(cx));
    assert!(markdown.starts_with("first!\n") && markdown.contains("isonomic:acme.gauge"));
    let bytes = vcx.read(|cx| editor.save(cx)).unwrap();
    assert!(!bytes.is_empty());

    failing.set(false);
    assert!(!vcx.update(|_, cx| editor.resume("acme.gauge", cx)), "it was not suspended");
    draw(vcx);
    assert_eq!(vcx.read(|cx| editor.faults(cx)).len(), 1, "no new fault once it draws");
}
