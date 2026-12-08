// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The block types (features 40 to 57), made the way a person makes
//! them: typed rules and the insert menu.

use editor_model::PropValue;

use crate::e2e::script::{Check, Probe, Scenario, Target};

fn prop_of((view, cx): Probe, block: usize, name: &str) -> Option<PropValue> {
    let doc = view.state().read(cx).snapshot();
    doc.get(*doc.flat().get(block)?)?.props.get(name).cloned()
}

fn code_has_a_language(probe: Probe) -> Result<(), String> {
    match prop_of(probe, 0, "language") {
        Some(PropValue::Text(language)) if !language.is_empty() => Ok(()),
        other => Err(format!("language {other:?}")),
    }
}

fn first_is_collapsed((view, cx): Probe) -> Result<(), String> {
    let state = view.state().read(cx);
    let doc = state.snapshot();
    let id = doc.flat()[0];
    let child = *doc.flat().get(1).ok_or("no child")?;
    if !state.is_collapsed(id) {
        return Err("the toggle is open".to_owned());
    }
    match view.leaf_bounds(child) {
        None => Ok(()),
        Some(_) => Err("the child is still drawn".to_owned()),
    }
}

fn first_is_open((view, cx): Probe) -> Result<(), String> {
    let state = view.state().read(cx);
    let doc = state.snapshot();
    if state.is_collapsed(doc.flat()[0]) {
        return Err("the toggle is collapsed".to_owned());
    }
    let child = *doc.flat().get(1).ok_or("no child")?;
    view.leaf_bounds(child).map(|_| ()).ok_or_else(|| "the child is not drawn".to_owned())
}

fn under_first((view, cx): Probe) -> Result<(), String> {
    let doc = view.state().read(cx).snapshot();
    let flat = doc.flat();
    let child = *flat.get(1).ok_or("no second block")?;
    if doc.parent(child) == Some(flat[0]) { Ok(()) } else { Err("not a child".to_owned()) }
}

pub fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario::new("paragraphs_are_typed_and_split", &[40], "")
            .typed("first")
            .keys("enter")
            .typed("second")
            .expect(Check::Kind(1, "paragraph"))
            .markdown("first\n\nsecond\n"),
        Scenario::new("headings_of_three_levels", &[41, 66], "")
            .typed("# One")
            .keys("enter")
            .typed("## Two")
            .keys("enter")
            .typed("### Three")
            .markdown("# One\n\n## Two\n\n### Three\n")
            .shot("headings"),
        Scenario::new("a_bulleted_list_grows_with_enter", &[42, 66], "")
            .typed("- one")
            .keys("enter")
            .typed("two")
            .markdown("- one\n- two\n"),
        Scenario::new("a_numbered_list_is_numbered_when_drawn", &[43, 66], "")
            .typed("1. one")
            .keys("enter")
            .typed("two")
            .keys("enter")
            .typed("three")
            .markdown("1. one\n2. two\n3. three\n")
            .click(Target::End(1))
            .keys("escape alt-shift-up")
            .markdown("1. two\n2. one\n3. three\n")
            .shot("numbered"),
        Scenario::new("a_todo_is_typed_and_ticked", &[44, 66], "")
            .typed("[] buy milk")
            .expect(Check::Kind(0, "todo"))
            .click(Target::Before(0, 12.))
            .markdown("- [x] buy milk\n")
            .shot("ticked"),
        Scenario::new("a_quote_is_typed", &[45, 66], "")
            .typed("> wise words")
            .expect(Check::Kind(0, "quote"))
            .markdown("> wise words\n"),
        Scenario::new("a_divider_is_typed", &[46, 66], "above\n")
            .click(Target::End(0))
            .keys("enter")
            .typed("---")
            .expect(Check::Kind(1, "divider"))
            .expect(Check::Kind(2, "paragraph")),
        Scenario::new("a_code_block_takes_a_language", &[47, 66], "")
            .typed("```")
            .expect(Check::Kind(0, "code"))
            .typed("let x = 1;")
            .click(Target::LanguageButton(0))
            .shot("language-list")
            .click(Target::LanguageChoice(1))
            .expect(Check::Custom("a language", code_has_a_language))
            .keys("secondary-z")
            .expect(Check::Kind(0, "code")),
        Scenario::new("a_callout_from_the_insert_menu", &[48, 79], "")
            .typed("/callout")
            .expect(Check::InsertMenuOpen(true))
            .keys("enter")
            .expect(Check::Kind(0, "callout"))
            .typed("Note this")
            .shot("callout"),
        Scenario::new("a_toggle_collapses_its_children", &[49], "")
            .typed("/toggle list")
            .keys("enter")
            .typed("Details")
            .keys("enter tab")
            .typed("hidden")
            .expect(Check::Custom("a child", under_first))
            .click(Target::Before(0, 10.))
            .expect(Check::Custom("collapsed", first_is_collapsed))
            .shot("collapsed")
            .click(Target::End(0))
            .keys("secondary-enter")
            .expect(Check::Custom("open", first_is_open)),
        Scenario::new(
            "a_table_of_contents_goes_to_a_heading",
            &[55],
            "# Alpha\n\n## Beta\n\ntext\n",
        )
        .click(Target::End(2))
        .keys("enter")
        .typed("/contents")
        .keys("enter")
        .expect(Check::Kind(3, "table_of_contents"))
        .shot("contents")
        .click(Target::ContentsEntry(1))
        .expect(Check::Caret(1, 0)),
    ]
}
