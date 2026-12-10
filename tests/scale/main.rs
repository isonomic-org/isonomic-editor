// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Large documents stay correct. These tests are slow in a debug build,
//! so each is ignored and the target runs them alone:
//! `cargo test -p editor-qa --test scale -- --ignored`. None of them shows
//! a known defect, so that run passes. Timings are in the `scale` example.

use editor_commands as cmd;
use editor_model::{InlineText, Intent, Mark, MarkKind, Op, Selection, Transaction, kinds};
use editor_qa::{Session, assert_valid, fingerprint, flat_paragraphs, reopened, sync};

mod tables;

const BLOCKS: usize = 10_000;

fn big_session() -> Session {
    let mut session = Session::new(1);
    let tx = flat_paragraphs(&mut session.store, BLOCKS);
    session.store.apply_unrecorded(&tx).unwrap();
    session
}

#[test]
#[ignore = "large: 10,000 blocks; run with --test scale -- --ignored"]
fn ten_thousand_blocks_round_trip_and_sync() {
    let mut a = big_session();
    assert_eq!(a.doc().len(), BLOCKS + 1);
    assert_valid(&a.doc(), "built");
    let mut b = a.join(2);
    assert_eq!(fingerprint(&b.doc()), fingerprint(&a.doc()));
    let middle = a.doc().root()[BLOCKS / 2];
    a.selection = Selection::caret(middle, 0);
    a.type_text("typed in the middle ");
    let last = b.doc().root()[BLOCKS - 1];
    b.selection = Selection::caret(last, 0);
    b.type_text("typed at the end ");
    let doc = b.doc();
    let tx = cmd::split_block(&doc, &b.selection, b.store.ids());
    b.run(tx);
    sync(&mut a, &mut b);
    assert_eq!(fingerprint(&a.doc()), fingerprint(&b.doc()));
    assert_eq!(fingerprint(&reopened(&a.store, 3)), fingerprint(&a.doc()));
    while a.undo() {}
    sync(&mut a, &mut b);
    let doc = a.doc();
    assert!(!doc.get(middle).unwrap().content.text().starts_with("typed"));
    assert!(doc.get(last).unwrap().content.text().starts_with("typed at the end"));
}

#[test]
#[ignore = "large: 10,000 blocks; run with --test scale -- --ignored"]
fn select_all_delete_and_undo_at_scale() {
    let mut session = big_session();
    let before = fingerprint(&session.doc());
    let doc = session.doc();
    let mut sel = session.selection.clone();
    for _ in 0..3 {
        if let Some(next) = cmd::select_all(&doc, &sel) {
            sel = next;
        }
    }
    session.selection = sel.clone();
    assert!(session.run(cmd::delete_selection(&doc, &sel)));
    assert!(session.doc().len() < 5);
    assert_valid(&session.doc(), "deleted");
    assert!(session.undo());
    assert_eq!(fingerprint(&session.doc()), before);
}

#[test]
#[ignore = "large: 10,000 blocks; run with --test scale -- --ignored"]
fn paste_thousands_of_blocks() {
    let mut session = big_session();
    let doc = session.doc();
    let first = doc.root()[0];
    session.selection = Selection::caret(first, 0);
    let small = cmd::copy_fragment(&doc, &Selection::Blocks(doc.root()[..3000].to_vec())).unwrap();
    let tx = cmd::insert_fragment(&doc, &session.selection, &small, session.store.ids());
    assert!(session.run(tx));
    assert_eq!(session.doc().len(), BLOCKS + 1 + 3000);
    assert_valid(&session.doc(), "pasted");
    assert!(session.undo());
    assert_eq!(session.doc().len(), BLOCKS + 1);
}

#[test]
#[ignore = "large: 1 MiB of text; run with --test scale -- --ignored"]
fn a_mebibyte_of_text_in_one_block() {
    let mut session = Session::new(1);
    let id = session.doc().root()[0];
    let chunk = "\u{6F22}\u{5B57} e\u{301} \u{1F44D}\u{1F3FD} ".repeat(1 << 13);
    let doc = session.doc();
    assert!(session.run(cmd::insert_text(&doc, &session.selection, &chunk, None)));
    session.selection = Selection::caret(id, chunk.len() / 2 - (chunk.len() / 2) % 22);
    session.type_text("middle");
    let doc = session.doc();
    let sel = Selection::range(id, 0, doc.get(id).unwrap().content.len());
    session.run(cmd::toggle_mark(&doc, &sel, editor_model::MarkKind::Bold, None));
    assert_valid(&session.doc(), "big text");
    assert_eq!(fingerprint(&reopened(&session.store, 2)), fingerprint(&session.doc()));
    let doc = session.doc();
    session.run(cmd::convert_block(
        &doc,
        &Selection::caret(id, 0),
        kinds::CODE,
        &Default::default(),
    ));
    assert_valid(&session.doc(), "as code");
}

#[test]
#[ignore = "large: 10,000 blocks; run with --test scale -- --ignored"]
fn commands_on_every_block_at_scale() {
    let mut session = big_session();
    let before = fingerprint(&session.doc());
    let doc = session.doc();
    let all = Selection::Blocks(doc.root().to_vec());
    let props = Default::default();
    assert!(session.run(cmd::convert_block(&doc, &all, kinds::QUOTE, &props)));
    let doc = session.doc();
    assert!(session.run(cmd::indent(&doc, &Selection::Blocks(doc.root()[1..BLOCKS].to_vec()))));
    assert_eq!(session.doc().root().len(), 2);
    assert_valid(&session.doc(), "indented");
    let doc = session.doc();
    assert!(session.run(cmd::delete_selection(&doc, &Selection::Blocks(doc.flat()))));
    assert!(session.doc().len() < 3);
    while session.undo() {}
    assert_eq!(fingerprint(&session.doc()), before);
}

#[test]
#[ignore = "large: 1 MiB of text; run with --test scale -- --ignored"]
fn replace_all_and_many_marks_in_a_mebibyte() {
    let mut session = Session::new(1);
    let id = session.doc().root()[0];
    // A match every 120 bytes: about 8,700 in the block.
    let text = format!("ab cd {}", "w".repeat(114)).repeat((1 << 20) / 120 - 10);
    let tx = Transaction::new(Intent::Command).op(Op::ReplaceText {
        id,
        range: 0..0,
        with: InlineText::plain(&text),
    });
    session.store.apply(&tx, None).unwrap();
    let mut marks = Transaction::new(Intent::Command);
    for start in (0..text.len() / 2).step_by(120).take(4_000) {
        let mark = Mark::new(MarkKind::Bold, None);
        marks.ops.push(Op::AddMark { id, range: start..start + 4, mark });
    }
    session.store.apply(&marks, None).unwrap();
    let doc = session.doc();
    let found = cmd::find_text(&doc, "cd");
    assert!(session.run(cmd::replace_matches(&doc, &found, "X")));
    assert_eq!(session.doc().get(id).unwrap().content.text(), text.replace("cd", "X"));
    assert_valid(&session.doc(), "replaced");
    assert_eq!(fingerprint(&reopened(&session.store, 2)), fingerprint(&session.doc()));
}

#[test]
#[ignore = "large: 900 KB of Markdown; run with --test scale -- --ignored"]
fn markdown_with_delimiters_that_have_no_partner() {
    // Each opener here has no closer; reading searches for each kind
    // once, so a paragraph near the text limit reads in about linear time.
    for unit in ["[ ", "<u>a ", "[a](b ", "a<u>"] {
        let source = unit.repeat(900_000 / unit.len());
        let doc = editor_formats::from_markdown(
            &source,
            editor_qa::registry(),
            &mut editor_model::SeqIds::new(3),
        );
        assert_eq!(doc.root().len(), 1, "{unit:?}");
        let text = doc.get(doc.root()[0]).unwrap().content.text();
        assert!(text == source.trim(), "{unit:?}: the text is kept as it is");
    }
}

#[test]
#[ignore = "large: 1.7 MB of canonical JSON; run with --test scale -- --ignored"]
fn canonical_json_with_many_marks_or_atoms_on_one_block() {
    // One entry per mark or atom; reading builds the runs in one sweep,
    // so this reads in about linear time. Past the limit on runs the
    // block is left out.
    let read = |content: String| {
        let input = format!(
            r#"{{"format":"isonomic.doc/1","blocks":[{{"id":"1","type":"paragraph","content":{content}}}]}}"#
        );
        let limits = editor_model::Limits::default();
        assert!(input.len() < limits.paste_bytes);
        editor_formats::from_json(&input, editor_qa::registry(), limits).unwrap()
    };
    for n in [4_000, 40_000] {
        let marks: Vec<String> = (0..n)
            .map(|i| format!(r#"{{"start":{},"end":{},"type":"bold"}}"#, 2 * i, 2 * i + 1))
            .collect();
        let text = "a".repeat(2 * n);
        let doc = read(format!(r#"{{"text":"{text}","marks":[{}]}}"#, marks.join(",")));
        assert_eq!(doc.len(), usize::from(n < 5_000), "{n} marks");
        let atoms: Vec<String> =
            (0..n).map(|i| format!(r#"{{"at":{},"kind":"m"}}"#, 3 * i)).collect();
        let text = "\u{FFFC}".repeat(n);
        let doc = read(format!(r#"{{"text":"{text}","atoms":[{}]}}"#, atoms.join(",")));
        assert_eq!(doc.len(), usize::from(n < 5_000), "{n} atoms");
    }
}
