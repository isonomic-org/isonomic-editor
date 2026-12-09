// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! An app's commands, run by name with `Command::Custom`, behind the
//! `extend-preview` feature: one undo step each, nothing changed when
//! one panics, makes no edit, is not registered or is given arguments
//! past the limits.
#![cfg(feature = "extend-preview")]

extern crate ui as gpui;

use isonomic_editor::extend::*;
use isonomic_editor::{Command, Editor, Options};
use ui::TestAppContext;

/// Adds a paragraph holding the text it is given at the end.
struct Stamp;

impl BlockCommand for Stamp {
    fn name(&self) -> &str {
        "acme.stamp"
    }

    fn run(&self, cx: &mut CommandCx<'_>, args: &PropValue) -> Option<Edit> {
        let text = args.as_text()?.to_owned();
        let doc = cx.document();
        let (index, id) = (doc.children(None).len(), cx.new_id());
        Some(Edit::new().insert_block(None, index, id, "paragraph", Props::new(), &text))
    }
}

struct Fails;

impl BlockCommand for Fails {
    fn name(&self) -> &str {
        "acme.fails"
    }

    fn run(&self, _: &mut CommandCx<'_>, _: &PropValue) -> Option<Edit> {
        panic!("the command fails on purpose")
    }
}

fn editor(read_only: bool, cx: &mut TestAppContext) -> Editor {
    cx.update(isonomic_editor::init);
    let extensions = Extensions::new().command(Stamp).command(Fails).build().unwrap();
    let options = Options::new(1).extensions(extensions).read_only(read_only);
    cx.update(|cx| Editor::from_markdown("first\n", options, cx))
}

fn custom(name: &str, args: impl Into<PropValue>) -> Command {
    Command::Custom { name: name.to_owned(), args: CommandArgs::new(args) }
}

fn markdown(editor: &Editor, cx: &mut TestAppContext) -> String {
    cx.read(|cx| editor.markdown(cx))
}

#[ui::test]
fn a_command_runs_by_name_as_one_undo_step(cx: &mut TestAppContext) {
    let editor = editor(false, cx);
    assert!(cx.update(|cx| editor.run(custom("acme.stamp", "second"), cx)));
    assert_eq!(markdown(&editor, cx), "first\n\nsecond\n");
    assert!(cx.update(|cx| editor.run(Command::Undo, cx)));
    assert_eq!(markdown(&editor, cx), "first\n");

    // Nothing to do: wrong arguments, a name nobody registered.
    assert!(!cx.update(|cx| editor.run(custom("acme.stamp", 7), cx)));
    assert!(!cx.update(|cx| editor.run(custom("acme.other", "x"), cx)));
    assert_eq!(markdown(&editor, cx), "first\n");
}

#[ui::test]
fn a_command_that_panics_or_is_given_too_much_changes_nothing(cx: &mut TestAppContext) {
    let editor = editor(false, cx);
    assert!(!cx.update(|cx| editor.run(custom("acme.fails", PropValue::Null), cx)));
    let big = "x".repeat(MOST_ARGS_BYTES + 1);
    assert!(!cx.update(|cx| editor.run(custom("acme.stamp", big), cx)));
    let mut deep = PropValue::Text("deep".into());
    for _ in 0..MOST_ARGS_DEPTH + 1 {
        deep = PropValue::List(vec![deep]);
    }
    let args = CommandArgs::new(deep);
    assert_eq!(args.value(), None, "held as none");
    assert!(!cx.update(|cx| editor.run(Command::Custom { name: "acme.stamp".into(), args }, cx)));
    assert_eq!(markdown(&editor, cx), "first\n");
    assert!(!cx.read(|cx| editor.can_undo(cx)), "no undo step was made");
}

#[ui::test]
fn a_read_only_editor_runs_no_command(cx: &mut TestAppContext) {
    let editor = editor(true, cx);
    assert!(!cx.update(|cx| editor.run(custom("acme.stamp", "second"), cx)));
    assert_eq!(markdown(&editor, cx), "first\n");
}

#[test]
fn arguments_compare_as_their_canonical_text() {
    let map = |pairs: &[(&str, i64)]| {
        PropValue::Map(pairs.iter().map(|(k, v)| ((*k).to_owned(), PropValue::Int(*v))).collect())
    };
    let a = CommandArgs::new(map(&[("b", 2), ("a", 1)]));
    let b = CommandArgs::new(map(&[("a", 1), ("b", 2)]));
    assert_eq!(a, b);
    assert_eq!(a.as_json(), Some(r#"{"a":1,"b":2}"#));
    assert_eq!(a.value(), Some(map(&[("a", 1), ("b", 2)])));
    assert_eq!(CommandArgs::default().value(), Some(PropValue::Null));
}

#[test]
fn a_misnamed_or_repeated_command_is_refused() {
    struct Named(&'static str);
    impl BlockCommand for Named {
        fn name(&self) -> &str {
            self.0
        }
        fn run(&self, _: &mut CommandCx<'_>, _: &PropValue) -> Option<Edit> {
            None
        }
    }
    let refused = |set: ExtensionsBuilder| set.build().err();
    assert_eq!(
        refused(Extensions::new().command(Named("stamp"))),
        Some(ExtendError::Command(CommandError::Name("stamp".into())))
    );
    assert_eq!(
        refused(Extensions::new().command(Named("acme.a")).command(Named("acme.a"))),
        Some(ExtendError::Command(CommandError::Twice("acme.a".into())))
    );
}
