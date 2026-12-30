// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Text an input method is still composing: marked text with a caret
//! inside it, CJK and emoji compositions, input rules held back until
//! the commit, undo after a commit, and edits from another replica
//! while text is marked.

extern crate ui as gpui;

mod common;

use std::sync::Arc;

use common::{blocks, keys, markdown, open, selection, settle};
use editor_blocks::standard_registry;
use editor_gpui::EditorView;
use editor_model::{InlineText, Intent, Op, Selection, Transaction, kinds};
use editor_store::Store;
use ui::{Entity, EntityInputHandler, TestAppContext, VisualTestContext};

/// Sends one update of the composition, as an input method does.
fn mark(view: &Entity<EditorView>, cx: &mut VisualTestContext, text: &str) {
    view.update_in(cx, |view, window, cx| {
        view.replace_and_mark_text_in_range(None, text, None, window, cx);
    });
}

/// Sends one update with all of the marked text selected, as the input
/// methods of macOS do for a clause or a syllable.
fn mark_with_caret(view: &Entity<EditorView>, cx: &mut VisualTestContext, text: &str) {
    let end = text.encode_utf16().count();
    view.update_in(cx, |view, window, cx| {
        view.replace_and_mark_text_in_range(None, text, Some(0..end), window, cx);
    });
}

/// Commits the composition.
fn commit(view: &Entity<EditorView>, cx: &mut VisualTestContext, text: &str) {
    view.update_in(cx, |view, window, cx| view.replace_text_in_range(None, text, window, cx));
    settle(cx);
}

fn marked(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Option<std::ops::Range<usize>> {
    view.update_in(cx, |view, window, cx| view.marked_text_range(window, cx))
}

fn text(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> String {
    view.read_with(cx, |view, cx| {
        let doc = view.state().read(cx).snapshot();
        doc.get(doc.flat()[0]).unwrap().content.text().to_owned()
    })
}

fn kind(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> String {
    view.read_with(cx, |view, cx| {
        let doc = view.state().read(cx).snapshot();
        doc.get(doc.flat()[0]).unwrap().kind.as_str().to_owned()
    })
}

#[ui::test]
fn marked_text_with_a_caret_inside_it(cx: &mut TestAppContext) {
    // Pinyin: the caret sits inside the marked text while it is being
    // composed, then the input method commits the characters.
    let (view, cx) = open(cx, "ab");
    let id = blocks(&view, cx)[0];
    keys(cx, "right");
    view.update_in(cx, |view, window, cx| {
        view.replace_and_mark_text_in_range(None, "ni", Some(1..1), window, cx);
        view.replace_and_mark_text_in_range(None, "ni h", Some(4..4), window, cx);
        view.replace_and_mark_text_in_range(None, "nihao", Some(2..2), window, cx);
        assert_eq!(view.marked_text_range(window, cx), Some(1..6));
    });
    settle(cx);
    assert_eq!(selection(&view, cx), Selection::caret(id, 3));
    commit(&view, cx, "\u{4f60}\u{597d}");
    assert_eq!(markdown(&view, cx), "a\u{4f60}\u{597d}b\n");
    assert_eq!(selection(&view, cx), Selection::caret(id, 7));
    assert_eq!(marked(&view, cx), None);
}

#[ui::test]
fn a_marked_range_given_by_the_platform_replaces_that_range(cx: &mut TestAppContext) {
    // Some input methods name the marked range on every update.
    let (view, cx) = open(cx, "x");
    keys(cx, "right");
    view.update_in(cx, |view, window, cx| {
        view.replace_and_mark_text_in_range(None, "k", None, window, cx);
        view.replace_and_mark_text_in_range(Some(1..2), "\u{304b}", None, window, cx);
        view.replace_text_in_range(Some(1..2), "\u{6f22}", window, cx);
    });
    settle(cx);
    assert_eq!(markdown(&view, cx), "x\u{6f22}\n");
}

#[ui::test]
fn input_rules_wait_for_the_commit(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "");
    let id = blocks(&view, cx)[0];
    keys(cx, "-");
    mark(&view, cx, " ");
    settle(cx);
    assert_eq!(kind(&view, cx), kinds::PARAGRAPH, "no rule while marked");
    assert_eq!(text(&view, cx), "- ");
    mark(&view, cx, " a");
    settle(cx);
    assert_eq!(kind(&view, cx), kinds::PARAGRAPH);
    assert_eq!(marked(&view, cx), Some(1..3));
    commit(&view, cx, " ");
    // The committed text is typed text: the rule fires now.
    assert_eq!(kind(&view, cx), kinds::BULLETED);
    assert_eq!(selection(&view, cx), Selection::caret(id, 0));
    assert_eq!(marked(&view, cx), None);
}

#[ui::test]
fn a_slash_composed_opens_no_menu_until_committed(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "");
    mark(&view, cx, "/");
    settle(cx);
    let open_menu = |view: &Entity<EditorView>, cx: &mut VisualTestContext| {
        view.read_with(cx, |view, cx| view.state().read(cx).insert_menu().is_some())
    };
    assert!(!open_menu(&view, cx));
    commit(&view, cx, "/");
    assert!(open_menu(&view, cx));
}

#[ui::test]
fn emoji_with_combining_marks_compose_and_commit(cx: &mut TestAppContext) {
    // A keycap and a skin tone: each update replaces the last, and the
    // caret ends after the whole grapheme.
    let (view, cx) = open(cx, "a");
    let id = blocks(&view, cx)[0];
    keys(cx, "right");
    mark(&view, cx, "1");
    mark(&view, cx, "1\u{fe0f}");
    mark(&view, cx, "1\u{fe0f}\u{20e3}");
    assert_eq!(marked(&view, cx), Some(1..4));
    commit(&view, cx, "\u{1f44d}\u{1f3fd}");
    assert_eq!(markdown(&view, cx), "a\u{1f44d}\u{1f3fd}\n");
    assert_eq!(selection(&view, cx), Selection::caret(id, 9));
    keys(cx, "backspace");
    assert_eq!(markdown(&view, cx), "a\n");
}

#[ui::test]
fn undo_after_a_commit_takes_back_the_whole_composition(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "ab");
    let id = blocks(&view, cx)[0];
    keys(cx, "right");
    mark(&view, cx, "\u{3131}");
    mark(&view, cx, "\u{ac00}");
    mark(&view, cx, "\u{ac01}");
    commit(&view, cx, "\u{ac01}");
    assert_eq!(markdown(&view, cx), "a\u{ac01}b\n");
    // Typing somewhere else is a step of its own.
    keys(cx, "right x");
    assert_eq!(markdown(&view, cx), "a\u{ac01}bx\n");
    keys(cx, "secondary-z");
    assert_eq!(markdown(&view, cx), "a\u{ac01}b\n");
    // No update of the composition is a step of its own.
    keys(cx, "secondary-z");
    assert_eq!(markdown(&view, cx), "ab\n");
    assert_eq!(selection(&view, cx), Selection::caret(id, 1));
    keys(cx, "secondary-shift-z");
    assert_eq!(markdown(&view, cx), "a\u{ac01}b\n");
    keys(cx, "secondary-z");
    // A composition right after typed text joins that run of typing,
    // as one more typed character would.
    keys(cx, "x");
    mark(&view, cx, "\u{3131}");
    commit(&view, cx, "\u{3131}");
    assert_eq!(markdown(&view, cx), "ax\u{3131}b\n");
    keys(cx, "secondary-z");
    assert_eq!(markdown(&view, cx), "ab\n");
}

#[ui::test]
fn an_edit_from_another_replica_while_composing(cx: &mut TestAppContext) {
    // Text another replica puts in before the composition moves it;
    // the next update and the commit still replace only the marked
    // text.
    let (view, cx) = open(cx, "ab");
    let id = blocks(&view, cx)[0];
    keys(cx, "right");
    mark(&view, cx, "k");
    mark(&view, cx, "\u{304b}");
    let bytes = view.update_in(cx, |view, _, cx| {
        view.state().update(cx, |s, _| s.store_mut().export_snapshot().unwrap())
    });
    let mut other = Store::open(Arc::new(standard_registry()), 9, &bytes).unwrap();
    let version = other.version();
    let op = Op::ReplaceText { id, range: 0..0, with: InlineText::plain("zz") };
    other.apply(&Transaction::new(Intent::Command).op(op), None).unwrap();
    let update = other.export_since(&version).unwrap();
    view.update_in(cx, |view, _, cx| {
        view.state().update(cx, |s, cx| {
            s.store_mut().import(&update).unwrap();
            s.refresh(cx);
        })
    });
    settle(cx);
    assert_eq!(markdown(&view, cx), "zza\u{304b}b\n");
    assert_eq!(marked(&view, cx), Some(3..4));
    mark(&view, cx, "\u{304b}\u{306a}");
    commit(&view, cx, "\u{4eee}\u{540d}");
    assert_eq!(markdown(&view, cx), "zza\u{4eee}\u{540d}b\n");
    assert_eq!(marked(&view, cx), None);
}

#[ui::test]
fn unmarking_keeps_the_text_and_counts_it_as_typed(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "");
    keys(cx, "#");
    mark(&view, cx, " ");
    assert_eq!(kind(&view, cx), kinds::PARAGRAPH);
    view.update_in(cx, |view, window, cx| view.unmark_text(window, cx));
    settle(cx);
    assert_eq!(kind(&view, cx), kinds::HEADING);
    assert_eq!(marked(&view, cx), None);
    // Unmarking with nothing marked does nothing.
    view.update_in(cx, |view, window, cx| view.unmark_text(window, cx));
    assert_eq!(kind(&view, cx), kinds::HEADING);
}

#[ui::test]
fn marked_text_another_replica_changes_is_marked_no_more(cx: &mut TestAppContext) {
    // When the marked text is not there as it was put in, the next
    // update goes in at the selection and replaces nothing else.
    let (view, cx) = open(cx, "ab");
    let id = blocks(&view, cx)[0];
    keys(cx, "right");
    mark(&view, cx, "\u{304b}\u{306a}");
    let bytes = view.update_in(cx, |view, _, cx| {
        view.state().update(cx, |s, _| s.store_mut().export_snapshot().unwrap())
    });
    let mut other = Store::open(Arc::new(standard_registry()), 9, &bytes).unwrap();
    let version = other.version();
    let op = Op::ReplaceText { id, range: 1..4, with: InlineText::new() };
    other.apply(&Transaction::new(Intent::Command).op(op), None).unwrap();
    let update = other.export_since(&version).unwrap();
    view.update_in(cx, |view, _, cx| {
        view.state().update(cx, |s, cx| {
            s.store_mut().import(&update).unwrap();
            s.refresh(cx);
        })
    });
    settle(cx);
    assert_eq!(text(&view, cx), "a\u{306a}b");
    assert_eq!(marked(&view, cx), None);
    commit(&view, cx, "\u{4eee}");
    // Where it goes is wherever the selection ended up after the
    // remote edit; nothing else is taken out.
    let text = text(&view, cx);
    assert_eq!(text.replacen('\u{4eee}', "", 1), "a\u{306a}b", "{text}");
}

#[ui::test]
fn undo_while_composing_ends_the_composition(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "ab");
    keys(cx, "right");
    mark(&view, cx, "\u{304b}");
    keys(cx, "secondary-z");
    assert_eq!(text(&view, cx), "ab");
    assert_eq!(marked(&view, cx), None);
    commit(&view, cx, "\u{4eee}");
    assert_eq!(text(&view, cx), "a\u{4eee}b");
}

#[ui::test]
fn a_remote_edit_that_joins_the_composition_into_the_grapheme_before(cx: &mut TestAppContext) {
    // Another replica puts a joiner between the text and the
    // composition, so they become one grapheme; the composition is still
    // found and replaced, not put in a second time.
    let (view, cx) = open(cx, "\u{1f469}");
    let id = blocks(&view, cx)[0];
    keys(cx, "right");
    mark(&view, cx, "\u{1f467}");
    let bytes = view.update_in(cx, |view, _, cx| {
        view.state().update(cx, |s, _| s.store_mut().export_snapshot().unwrap())
    });
    let mut other = Store::open(Arc::new(standard_registry()), 9, &bytes).unwrap();
    let version = other.version();
    let op = Op::ReplaceText { id, range: 4..4, with: InlineText::plain("\u{200d}") };
    other.apply(&Transaction::new(Intent::Command).op(op), None).unwrap();
    let update = other.export_since(&version).unwrap();
    view.update_in(cx, |view, _, cx| {
        view.state().update(cx, |s, cx| {
            s.store_mut().import(&update).unwrap();
            s.refresh(cx);
        })
    });
    settle(cx);
    assert_eq!(text(&view, cx), "\u{1f469}\u{200d}\u{1f467}");
    assert_eq!(marked(&view, cx), Some(3..5));
    commit(&view, cx, "\u{1f466}");
    assert_eq!(text(&view, cx), "\u{1f469}\u{200d}\u{1f466}");
}

#[ui::test]
fn a_korean_word_of_several_syllables_is_one_undo_step(cx: &mut TestAppContext) {
    // 한국: each syllable selected while composed, then ended as the
    // next one starts, by a commit, a replaced marked range or unmarking.
    for end in ["commit", "replace", "unmark"] {
        let (view, cx) = open(cx, "ab");
        keys(cx, "right");
        for syllable in ["\u{d55c}", "\u{ad6d}"] {
            mark_with_caret(&view, cx, "\u{314e}");
            mark_with_caret(&view, cx, syllable);
            match end {
                "commit" => commit(&view, cx, syllable),
                "replace" => {
                    let range = marked(&view, cx);
                    view.update_in(cx, |view, window, cx| {
                        view.replace_text_in_range(range, syllable, window, cx)
                    });
                }
                _ => view.update_in(cx, |view, window, cx| view.unmark_text(window, cx)),
            }
            settle(cx);
        }
        assert_eq!(markdown(&view, cx), "a\u{d55c}\u{ad6d}b\n", "ended by {end}");
        keys(cx, "secondary-z");
        assert_eq!(markdown(&view, cx), "ab\n", "one undo takes back the word ({end})");
    }
}

#[ui::test]
fn a_clause_the_input_method_selects_is_no_selection_here(cx: &mut TestAppContext) {
    // Japanese: while converting, the input method selects the clause
    // it converts. The editor keeps a caret: no selection is drawn and
    // the format toolbar does not open.
    let (view, cx) = open(cx, "ab");
    let id = blocks(&view, cx)[0];
    keys(cx, "right");
    mark_with_caret(&view, cx, "\u{306b}\u{307b}\u{3093}");
    mark_with_caret(&view, cx, "\u{65e5}\u{672c}");
    settle(cx);
    assert_eq!(selection(&view, cx), Selection::caret(id, 1 + 6), "a caret at the clause's end");
    let told = view.update_in(cx, |view, window, cx| view.selected_text_range(false, window, cx));
    assert_eq!(told.map(|told| told.range), Some(1..3), "the input method is told its clause");
    assert!(view.read_with(cx, |view, _| view.format_toolbar_bounds()).is_none());
    commit(&view, cx, "\u{65e5}\u{672c}");
    assert_eq!(markdown(&view, cx), "a\u{65e5}\u{672c}b\n");
    assert_eq!(selection(&view, cx), Selection::caret(id, 7));
    let told = view.update_in(cx, |view, window, cx| view.selected_text_range(false, window, cx));
    assert_eq!(told.map(|told| told.range), Some(3..3));
}

#[ui::test]
fn undo_after_explicit_syllable_replacements_restores_a_caret(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "");
    let id = blocks(&view, cx)[0];
    // An input method can replace the previous syllable after unmarking it.
    for (offset, stages) in [(0, ["ㅎ", "하", "한"]), (1, ["ㄱ", "그", "글"])] {
        for (index, stage) in stages.into_iter().enumerate() {
            let range = (index != 0).then_some(offset..offset + 1);
            view.update_in(cx, |view, window, cx| {
                view.replace_and_mark_text_in_range(range, stage, Some(0..1), window, cx);
                view.unmark_text(window, cx);
            });
        }
    }
    commit(&view, cx, " ");
    assert_eq!(text(&view, cx), "한글 ");
    keys(cx, "secondary-z");
    assert_eq!(text(&view, cx), "한글");
    assert_eq!(selection(&view, cx), Selection::caret(id, 6));
    keys(cx, "secondary-z");
    assert_eq!(text(&view, cx), "");
    assert_eq!(selection(&view, cx), Selection::caret(id, 0));
    assert_eq!(marked(&view, cx), None);
}

#[ui::test]
fn undo_after_distant_replacement_preserves_typing_and_caret(cx: &mut TestAppContext) {
    check_replacement_undo(cx, 0..1, "Xbcd");
}

#[ui::test]
fn undo_after_suffix_replacement_preserves_typing_and_caret(cx: &mut TestAppContext) {
    check_replacement_undo(cx, 2..4, "abX");
}

fn check_replacement_undo(cx: &mut TestAppContext, range: std::ops::Range<usize>, expected: &str) {
    let (view, cx) = open(cx, "");
    let id = blocks(&view, cx)[0];
    commit(&view, cx, "abcd");
    view.update_in(cx, |view, window, cx| {
        view.replace_text_in_range(Some(range), "X", window, cx);
    });
    settle(cx);
    assert_eq!(text(&view, cx), expected);
    keys(cx, "secondary-z");
    assert_eq!(text(&view, cx), "abcd");
    assert_eq!(selection(&view, cx), Selection::caret(id, 4));
    keys(cx, "secondary-z");
    assert_eq!(text(&view, cx), "");
    assert_eq!(selection(&view, cx), Selection::caret(id, 0));
}
