// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Two editors on replicas of one document (features 12, 13, 15, 16):
//! what one does while the other types, composes, drags or undoes.

use crate::e2e::script::{Check, Probe, Scenario, Step, Target};

/// The focused editor still has a selection in its document.
fn selection_valid((view, cx): Probe) -> Result<(), String> {
    let state = view.state().read(cx);
    let doc = state.snapshot();
    match state.selection().head() {
        Some(head) if doc.contains(head.block) => Ok(()),
        other => Err(format!("head {other:?} is not in the document")),
    }
}

pub fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario::new("both_type_in_one_block_at_once", &[16], "middle\n")
            .pair()
            .click(Target::Text { block: 0, offset: 0 })
            .typed("A ")
            .then(Step::Focus(1))
            .click(Target::End(0))
            .typed(" B")
            .then(Step::Sync)
            .expect(Check::Converged)
            .markdown("A middle B\n")
            .then(Step::Focus(0))
            .typed("again ")
            .then(Step::Sync)
            .expect(Check::Converged)
            .expect(Check::Text(0, "A again middle B".to_owned())),
        Scenario::new(
            "a_remote_delete_of_the_block_with_the_caret",
            &[16],
            "one\n\ntwo\n\nthree\n",
        )
        .pair()
        .click(Target::End(1))
        .then(Step::Focus(1))
        .click(Target::End(1))
        .keys("escape backspace")
        .then(Step::Sync)
        .then(Step::Focus(0))
        .expect(Check::Custom("a valid selection", selection_valid))
        .typed("x")
        .then(Step::Sync)
        .expect(Check::Converged),
        Scenario::new("undo_after_a_remote_edit_in_the_same_block", &[12, 13], "text\n")
            .pair()
            .click(Target::End(0))
            .typed(" local")
            .then(Step::Sync)
            .then(Step::Focus(1))
            .click(Target::Text { block: 0, offset: 0 })
            .typed("remote ")
            .then(Step::Sync)
            .then(Step::Focus(0))
            .keys("secondary-z")
            .expect(Check::Text(0, "remote text".to_owned()))
            .keys("secondary-shift-z")
            .expect(Check::Text(0, "remote text local".to_owned()))
            .then(Step::Sync)
            .expect(Check::Converged),
        Scenario::new("a_composition_while_a_remote_edit_arrives", &[15, 67], "hello world\n")
            .pair()
            .click(Target::End(0))
            .then(Step::Focus(1))
            .click(Target::Text { block: 0, offset: 0 })
            .typed("big ")
            .then(Step::Focus(0))
            .then(Step::Mark("k".into()))
            .then(Step::Sync)
            .then(Step::Mark("か".into()))
            .then(Step::Commit("火".into()))
            .then(Step::Sync)
            .expect(Check::Converged)
            .markdown("big hello world火\n"),
        Scenario::new(
            "a_dragged_block_reaches_the_other_editor",
            &[16, 70],
            "one\n\ntwo\n\nthree\n",
        )
        .pair()
        .then(Step::DragHandle { block: 0, to: Target::InRow(2, 0.75), escape: false })
        .then(Step::Sync)
        .expect(Check::Converged)
        .expect(Check::MarkdownOf(1, "two\n\nthree\n\none\n".to_owned()))
        .keys("secondary-z")
        .then(Step::Sync)
        .expect(Check::MarkdownOf(1, "one\n\ntwo\n\nthree\n".to_owned())),
        Scenario::new("a_remote_split_before_the_caret", &[15, 16], "alpha beta\n")
            .pair()
            .click(Target::End(0))
            .then(Step::Focus(1))
            .click(Target::Text { block: 0, offset: 5 })
            .keys("enter")
            .then(Step::Sync)
            .then(Step::Focus(0))
            .typed("!")
            .then(Step::Sync)
            .expect(Check::Converged)
            .markdown("alpha\n\n beta!\n"),
    ]
}
