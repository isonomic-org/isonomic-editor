// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! An app's commands, run by name with `Command::Custom`: one undo
//! step each, nothing changed when
//! one panics, makes no edit, is not registered or is given arguments
//! past the limits.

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
fn numbers_json_cannot_hold_are_refused_and_others_read_back_exactly(cx: &mut TestAppContext) {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(CommandArgs::new(PropValue::Float(bad)).as_json(), None);
        let nested = PropValue::List(vec![PropValue::Int(1), PropValue::Float(bad)]);
        assert_eq!(CommandArgs::new(nested).value(), None);
    }
    for good in [0.1, f64::MIN_POSITIVE, 1e300, -0.0, 1.0] {
        let back = CommandArgs::new(PropValue::Float(good)).value();
        let bits = match back {
            Some(PropValue::Float(read)) => Some(read.to_bits()),
            _ => None,
        };
        assert_eq!(bits, Some(good.to_bits()), "{good}");
    }
    for int in [i64::MIN, i64::MAX, 0] {
        assert_eq!(CommandArgs::new(int).value(), Some(PropValue::Int(int)));
    }
    let editor = editor(false, cx);
    assert!(!cx.update(|cx| editor.run(custom("acme.stamp", PropValue::Float(f64::NAN)), cx)));
}

#[ui::test]
fn commands_stay_with_an_editor_across_a_load(cx: &mut TestAppContext) {
    let editor = editor(false, cx);
    let bytes = cx.read(|cx| editor.save(cx)).unwrap();
    cx.update(|cx| editor.load(&bytes, 2, cx)).unwrap();
    assert!(cx.update(|cx| editor.run(custom("acme.stamp", "after"), cx)));
    assert_eq!(markdown(&editor, cx), "first\n\nafter\n");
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
    let names: Vec<&'static str> =
        (0..=MOST_COMMANDS).map(|at| &*format!("acme.c{at}").leak()).collect();
    let many = names.into_iter().fold(Extensions::new(), |set, name| set.command(Named(name)));
    assert_eq!(refused(many), Some(ExtendError::Command(CommandError::TooMany)));
}

/// Says it cannot run, or panics when asked.
struct Unable(&'static str, bool);

impl BlockCommand for Unable {
    fn name(&self) -> &str {
        self.0
    }

    fn run(&self, _: &mut CommandCx<'_>, _: &PropValue) -> Option<Edit> {
        panic!("never run")
    }

    fn is_enabled(&self, _: &CommandCx<'_>) -> bool {
        if self.1 {
            panic!("the check fails on purpose");
        }
        false
    }
}

#[ui::test]
fn a_command_that_cannot_run_does_not_run(cx: &mut TestAppContext) {
    cx.update(isonomic_editor::init);
    let set =
        Extensions::new().command(Unable("acme.off", false)).command(Unable("acme.odd", true));
    let options = Options::new(1).extensions(set.build().unwrap());
    let editor = cx.update(|cx| Editor::from_markdown("first\n", options, cx));
    assert!(!cx.update(|cx| editor.run(custom("acme.off", PropValue::Null), cx)));
    assert!(!cx.update(|cx| editor.run(custom("acme.odd", PropValue::Null), cx)));
    assert_eq!(markdown(&editor, cx), "first\n");
}

#[ui::test]
fn blocks_saved_as_a_fragment_go_in_as_copies(cx: &mut TestAppContext) {
    cx.update(isonomic_editor::init);
    let editor = cx.update(|cx| Editor::from_markdown("# Plan\n\n- one\n", Options::new(1), cx));
    let blocks = cx.read(|cx| editor.document(cx).root().to_vec());
    let saved = cx.read(|cx| editor.fragment(&blocks, cx)).unwrap();
    assert!(cx.read(|cx| editor.fragment(&[], cx)).is_none());
    let other = cx.update(|cx| Editor::new(Options::new(2), cx));
    assert!(cx.update(|cx| other.run(Command::InsertFragment(saved), cx)));
    assert_eq!(markdown(&other, cx), "# Plan\n\n- one\n");
    let copies = cx.read(|cx| other.document(cx).root().to_vec());
    assert!(copies.iter().all(|id| !blocks.contains(id)));
    assert!(!cx.update(|cx| other.run(Command::InsertFragment(b"{".to_vec()), cx)));
}
