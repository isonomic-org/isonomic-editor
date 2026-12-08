// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use editor_commands as cmd;
use editor_model::{Selection, is_grapheme_boundary};
use editor_qa::{PIECES, Rng, Session, assert_valid, fingerprint, reopened, sync};

fn text_of(session: &Session) -> String {
    let doc = session.doc();
    doc.get(doc.root()[0]).unwrap().content.text().to_owned()
}

/// Typing grapheme-heavy text and deleting it a grapheme at a time
/// leaves every caret on a boundary and ends with an empty block.
#[test]
fn backspace_removes_whole_graphemes() {
    let mut rng = Rng::new(11);
    let mut session = Session::new(1);
    let text = rng.text(PIECES, 60);
    session.type_text(&text);
    assert_eq!(text_of(&session), text);
    let count = editor_model::next_grapheme(&text, 0);
    assert!(count > 0);
    let mut steps = 0;
    while !text_of(&session).is_empty() {
        let doc = session.doc();
        assert!(session.run(cmd::delete_backward(&doc, &session.selection, cmd::Unit::Grapheme)));
        let head = session.selection.head().unwrap();
        assert!(is_grapheme_boundary(&text_of(&session), head.offset));
        steps += 1;
        assert!(steps < 1000);
    }
}

/// Two replicas type grapheme-heavy text at the same place; both end
/// with the same text, made of whole graphemes from each.
#[test]
fn concurrent_typing_at_one_place_converges() {
    for seed in 1..=8 {
        let mut rng = Rng::new(seed);
        let first = Session::new(1);
        let mut a = first.join(1);
        let mut b = first.join(2);
        a.type_text("start ");
        sync(&mut a, &mut b);
        for _ in 0..10 {
            let text = rng.text(PIECES, 3);
            let at = text_of(&a).len();
            a.selection = Selection::caret(a.doc().root()[0], at);
            a.type_text(&text);
            let text = rng.text(PIECES, 3);
            let at = text_of(&b).len();
            b.selection = Selection::caret(b.doc().root()[0], at);
            b.type_text(&text);
            if rng.chance(30) {
                sync(&mut a, &mut b);
            }
        }
        sync(&mut a, &mut b);
        assert_eq!(fingerprint(&a.doc()), fingerprint(&b.doc()), "seed {seed}");
        assert_valid(&a.doc(), "a");
        assert_eq!(fingerprint(&reopened(&a.store, 9)), fingerprint(&a.doc()));
    }
}

/// Word deletion across scripts with no spaces (CJK) and with joined
/// emoji never splits a grapheme.
#[test]
fn word_deletes_stay_on_boundaries() {
    let mut session = Session::new(1);
    session.type_text(
        "\u{6F22}\u{5B57}\u{304B}\u{306A} \u{1F469}\u{200D}\u{1F4BB}e\u{301}e\u{301} done",
    );
    while !text_of(&session).is_empty() {
        let doc = session.doc();
        if !session.run(cmd::delete_backward(&doc, &session.selection, cmd::Unit::Word)) {
            break;
        }
        let head = session.selection.head().unwrap();
        assert!(is_grapheme_boundary(&text_of(&session), head.offset));
    }
    assert_eq!(text_of(&session), "");
}

/// A literal object replacement character typed as text is plain text:
/// it survives a save and is not read back as an inline object.
#[test]
fn a_typed_placeholder_character_round_trips() {
    let mut session = Session::new(1);
    session.type_text("a\u{FFFC}b");
    let before = fingerprint(&session.doc());
    assert_valid(&session.doc(), "typed");
    assert_eq!(fingerprint(&reopened(&session.store, 2)), before);
}
