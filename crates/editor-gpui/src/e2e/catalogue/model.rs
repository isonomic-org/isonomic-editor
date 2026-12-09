// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The document model and the store (features 1 to 20), through the
//! window: what typing, splitting, undo and a second replica do to
//! IDs, types, text and revisions.

use editor_model::{Atom, Content, InlineText, Intent, Marks, Op, Props, Selection, Transaction};

use crate::EditorState;
use crate::e2e::script::{Check, Probe, Scenario, Step};

/// Puts a mention atom after the first character of the first block,
/// as a host's picker would, and the caret after it.
fn insert_atom(state: &mut EditorState, cx: &mut ui::Context<EditorState>) {
    let Some(id) = state.snapshot().flat().first().copied() else { return };
    let atom = Atom { kind: "mention".into(), attrs: Props::default() };
    let with = InlineText::atom(atom, Marks::default());
    let tx = Transaction::new(Intent::Command).op(Op::ReplaceText { id, range: 1..1, with });
    if state.store_mut().apply(&tx, None).is_ok() {
        state.refresh(cx);
        let after = 1 + editor_model::ATOM_CHAR.len_utf8();
        state.select(Selection::caret(id, after), cx);
    }
}

/// Puts a block of a type this editor does not know after the first.
fn insert_unknown(state: &mut EditorState, cx: &mut ui::Context<EditorState>) {
    use editor_model::IdSource as _;
    let id = state.store_mut().ids().next_id();
    let mut block = editor_model::BlockDraft::new(id, "example.board");
    block.text = InlineText::plain("kept as it is");
    let op = Op::InsertBlock { parent: None, index: 1, block };
    let tx = Transaction::new(Intent::Command).op(op);
    if state.store_mut().apply(&tx, None).is_ok() {
        state.refresh(cx);
    }
}

fn atom_count((view, cx): Probe) -> Result<(), String> {
    let doc = view.state().read(cx).snapshot();
    let id = doc.flat()[0];
    match &doc.get(id).map(|b| &b.content) {
        Some(Content::Inline(text)) => {
            let atoms = text.runs().iter().filter(|run| run.atom.is_some()).count();
            if atoms == 1 { Ok(()) } else { Err(format!("{atoms} atoms")) }
        }
        _ => Err("no rich text".to_owned()),
    }
}

/// The block of an unknown type is drawn as one row with no text in
/// it to put a caret in.
fn unknown_drawn((view, cx): Probe) -> Result<(), String> {
    let doc = view.state().read(cx).snapshot();
    let id = doc.flat()[1];
    view.row_bounds(id).ok_or("the unknown block is not drawn")?;
    match view.leaf_bounds(id) {
        Some(_) => Err("the unknown block is drawn as text".to_owned()),
        None => Ok(()),
    }
}

fn heading_level_one((view, cx): Probe) -> Result<(), String> {
    let doc = view.state().read(cx).snapshot();
    let block = doc.get(doc.flat()[0]).ok_or("no block")?;
    match block.props.get("level") {
        Some(editor_model::PropValue::Int(1)) | None => Ok(()),
        other => Err(format!("level {other:?}")),
    }
}

pub fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario::new("ids_stay_and_are_never_used_again", &[1], "one\n\ntwo\n")
            .then(Step::Remember)
            .click(crate::e2e::Target::End(0))
            .typed(" more")
            .expect(Check::SameIds)
            .keys("enter")
            .then(Step::Remember)
            .keys("secondary-z")
            .then(Step::Remember)
            .typed("x")
            .keys("enter")
            .expect(Check::Blocks(3))
            .expect(Check::NoReusedIds),
        Scenario::new("content_kinds_rich_plain_none", &[2], "rich\n\n```\nplain\n```\n\n---\n")
            .keys("shift-end secondary-b")
            .expect(Check::Kind(0, "paragraph"))
            .expect(Check::Kind(1, "code"))
            .expect(Check::Kind(2, "divider"))
            .keys("down home shift-end secondary-b")
            .markdown("**rich**\n\n```\nplain\n```\n\n---\n"),
        Scenario::new("child_policies_refuse_and_accept", &[3], "- a\n- b\n\n---\n\nc\n")
            .click(crate::e2e::Target::End(1))
            .keys("tab")
            .markdown("- a\n  - b\n\n---\n\nc\n")
            .click(crate::e2e::Target::End(3))
            .keys("tab")
            .expect(Check::Kind(3, "paragraph"))
            .markdown("- a\n  - b\n\n---\n\nc\n"),
        Scenario::new("an_atom_is_one_character", &[5], "ab\n")
            .then(Step::Host("a host inserts a mention", insert_atom))
            .expect(Check::Custom("one atom", atom_count))
            .keys("left")
            .expect(Check::Caret(0, 1))
            .keys("shift-right backspace")
            .markdown("ab\n"),
        Scenario::new("unknown_types_are_kept", &[6], "first\n")
            .then(Step::Host("a newer replica adds a block of its own type", insert_unknown))
            .expect(Check::Kind(1, "example.board"))
            .expect(Check::Custom("drawn as one row", unknown_drawn))
            .click(crate::e2e::Target::Row(1))
            .expect(Check::BlocksSelected(vec![1]))
            .typed("!")
            .expect(Check::Kind(1, "example.board"))
            .expect(Check::Text(1, "kept as it is".to_owned())),
        Scenario::new("an_unknown_block_is_a_block_without_text", &[6], "first\n\nlast\n")
            .then(Step::Host("a newer replica adds a block of its own type", insert_unknown))
            .click(crate::e2e::Target::End(0))
            .keys("right")
            .expect(Check::Caret(2, 0))
            .keys("left")
            .expect(Check::Caret(0, "first".len()))
            .click(crate::e2e::Target::Row(1))
            .expect(Check::BlocksSelected(vec![1]))
            .keys("alt-shift-up")
            .expect(Check::Kind(0, "example.board"))
            .expect(Check::BlocksSelected(vec![0]))
            .shot("unknown-block")
            .keys("backspace")
            .markdown("first\n\nlast\n")
            .keys("secondary-z")
            .expect(Check::Kind(0, "example.board"))
            .expect(Check::Text(0, "kept as it is".to_owned()))
            .keys("secondary-f")
            .typed("kept")
            .expect(Check::Found(0)),
        Scenario::new("props_have_defaults", &[7], "")
            .typed("# Title")
            .expect(Check::Kind(0, "heading"))
            .expect(Check::Custom("level 1", heading_level_one))
            .markdown("# Title\n"),
        Scenario::new("each_block_has_its_revision", &[10], "one\n\ntwo\n\nthree\n")
            .then(Step::Remember)
            .click(crate::e2e::Target::End(1))
            .typed("!")
            .expect(Check::Changed(vec![1])),
        Scenario::new("a_paste_is_one_transaction", &[11], "")
            .then(Step::Clipboard("a\n\nb\n\n- c\n".to_owned()))
            .keys("secondary-v")
            .expect(Check::Blocks(3))
            .keys("secondary-z")
            .markdown("\n"),
        Scenario::new("undo_takes_back_only_local_changes", &[12, 13, 16], "shared\n")
            .pair()
            .click(crate::e2e::Target::End(0))
            .typed(" mine")
            .then(Step::Focus(1))
            .click(crate::e2e::Target::Text { block: 0, offset: 0 })
            .typed("theirs ")
            .then(Step::Sync)
            .expect(Check::Converged)
            .then(Step::Focus(0))
            .keys("secondary-z")
            .then(Step::Sync)
            .markdown("theirs shared\n")
            .expect(Check::Converged),
        Scenario::new("typing_coalesces_into_one_undo_step", &[13], "")
            .typed("hello world")
            .keys("secondary-z")
            .markdown("\n")
            .keys("secondary-shift-z")
            .markdown("hello world\n"),
        Scenario::new("the_caret_holds_through_a_remote_insert", &[15], "hello world\n")
            .pair()
            .click(crate::e2e::Target::Text { block: 0, offset: 6 })
            .expect(Check::Caret(0, 6))
            .then(Step::Focus(1))
            .click(crate::e2e::Target::Text { block: 0, offset: 0 })
            .typed("big ")
            .then(Step::Sync)
            .then(Step::Focus(0))
            .expect(Check::Caret(0, 10))
            .typed("x")
            .markdown("big hello xworld\n"),
        Scenario::new("two_editors_converge", &[16], "one\n\ntwo\n")
            .pair()
            .click(crate::e2e::Target::End(0))
            .keys("enter")
            .typed("left")
            .then(Step::Focus(1))
            .click(crate::e2e::Target::End(1))
            .typed(" right")
            .keys("enter")
            .typed("- item")
            .then(Step::Sync)
            .expect(Check::Converged)
            .markdown("one\n\nleft\n\ntwo right\n\n- item\n")
            .shot("converged"),
    ]
}
