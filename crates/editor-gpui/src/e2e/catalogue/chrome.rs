// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The chrome around the text (features 79 to 92) and what is drawn
//! (93 to 99): menus, the block menu, the toolbar, find and replace,
//! placeholders, presets and drawing only what is in view.

use crate::e2e::script::{Check, Probe, Scenario, Step, Target};
use crate::{EditorView, Preset, ReplaceButton};

fn menu_has_headings((view, cx): Probe) -> Result<(), String> {
    let state = view.state().read(cx);
    let menu = state.insert_menu().ok_or("no menu")?;
    let titles: Vec<_> = menu.entries.iter().map(|entry| entry.title).collect();
    if !titles.is_empty() && titles.iter().all(|title| title.contains("eading")) {
        Ok(())
    } else {
        Err(format!("entries {titles:?}"))
    }
}

fn compact_menu_is_short((view, cx): Probe) -> Result<(), String> {
    let state = view.state().read(cx);
    let menu = state.insert_menu().ok_or("no menu")?;
    let kinds: Vec<_> = menu.entries.iter().map(|entry| entry.kind).collect();
    if kinds.iter().all(|kind| crate::COMPACT_KINDS.contains(kind)) {
        Ok(())
    } else {
        Err(format!("kinds {kinds:?}"))
    }
}

/// The open block menu ends inside the window, 700 pixels high.
fn block_menu_fits((view, _): Probe) -> Result<(), String> {
    let menu = view.block_menu_bounds().ok_or("no block menu")?;
    let bottom = f32::from(menu.bottom());
    if bottom <= 700. { Ok(()) } else { Err(format!("the menu ends at {bottom}")) }
}

fn block_link_copied((_, cx): Probe) -> Result<(), String> {
    let text = cx.read_from_clipboard().and_then(|item| item.text()).unwrap_or_default();
    if text.starts_with("#block-") { Ok(()) } else { Err(format!("clipboard {text:?}")) }
}

fn linked((view, cx): Probe) -> Result<(), String> {
    let markdown = view.state().read(cx).markdown();
    if markdown.starts_with("[go](#block-") {
        Ok(())
    } else {
        Err(format!("markdown {markdown:?}"))
    }
}

fn caret_on_last((view, cx): Probe) -> Result<(), String> {
    let state = view.state().read(cx);
    let last = *state.snapshot().flat().last().ok_or("no blocks")?;
    match state.selection().head() {
        Some(head) if head.block == last => Ok(()),
        other => Err(format!("head {other:?}")),
    }
}

fn placeholder_shown((view, cx): Probe) -> Result<(), String> {
    let doc = view.state().read(cx).snapshot();
    let block = doc.get(doc.flat()[0]).ok_or("no block")?;
    match crate::hint_for(block) {
        Some(_) => Ok(()),
        None => Err("no hint for the empty block".to_owned()),
    }
}

fn few_drawn((view, _): Probe) -> Result<(), String> {
    let drawn = view.drawn_leaves();
    if drawn > 0 && drawn < 100 { Ok(()) } else { Err(format!("{drawn} leaves drawn")) }
}

fn replace_with_dog(
    view: &mut EditorView,
    window: &mut ui::Window,
    cx: &mut ui::Context<EditorView>,
) {
    view.focus_replacement(window, cx);
    view.set_replacement("dog", window, cx);
}

fn many(count: usize) -> &'static str {
    let text: String = (0..count).map(|ix| format!("Paragraph {ix}\n\n")).collect();
    Box::leak(text.into_boxed_str())
}

pub fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario::new("the_insert_menu_filters_and_turns", &[79], "")
            .typed("/")
            .expect(Check::InsertMenuOpen(true))
            .shot("insert-menu")
            .typed("head")
            .expect(Check::Custom("headings only", menu_has_headings))
            .keys("down enter")
            .expect(Check::Kind(0, "heading"))
            .expect(Check::InsertMenuOpen(false))
            .expect(Check::Text(0, String::new())),
        Scenario::new("escape_closes_the_insert_menu_and_keeps_the_text", &[79], "")
            .typed("/quo")
            .keys("escape")
            .expect(Check::InsertMenuOpen(false))
            .markdown("/quo\n"),
        Scenario::new("a_click_on_an_insert_menu_entry", &[79], "")
            .typed("/quote")
            .click(Target::InsertMenu)
            .expect(Check::Kind(0, "quote"))
            .expect(Check::Text(0, String::new())),
        Scenario::new("the_block_menu_turns_moves_and_deletes", &[81, 83], "alpha\n\nbeta\n")
            .click(Target::Handle(1))
            .keys("up up up up enter")
            .markdown("beta\n\nalpha\n")
            .click(Target::Handle(0))
            .keys("up up enter")
            .markdown("alpha\n")
            .click(Target::Handle(0))
            .keys("down down enter")
            .expect(Check::Kind(0, "heading")),
        Scenario::new("copy_link_and_follow_it", &[82, 59], "go\n\nfirst\n\nsecond\n")
            .click(Target::Handle(2))
            .expect(Check::Custom("the menu fits the window", block_menu_fits))
            .keys("up enter")
            .expect(Check::Custom("a link to the block", block_link_copied))
            .then(Step::Click {
                at: Target::Text { block: 0, offset: 1 },
                clicks: 2,
                shift: false,
                secondary: false,
            })
            .keys("secondary-k secondary-v enter")
            .expect(Check::Custom("a link in the text", linked))
            .then(Step::Click {
                at: Target::Text { block: 0, offset: 1 },
                clicks: 1,
                shift: false,
                secondary: true,
            })
            .expect(Check::Custom("the caret went to the block", caret_on_last)),
        Scenario::new("the_toolbar_shows_on_a_selection_and_bolds", &[84], "alpha beta\n")
            .then(Step::Click {
                at: Target::Text { block: 0, offset: 1 },
                clicks: 2,
                shift: false,
                secondary: false,
            })
            .expect(Check::ToolbarShown(true))
            .shot("toolbar")
            .click(Target::ToolbarFirst)
            .markdown("**alpha** beta\n")
            .keys("right")
            .expect(Check::ToolbarShown(false)),
        Scenario::new("the_toolbar_takes_the_keys", &[83], "alpha\n")
            .keys("shift-end alt-f10 right enter")
            .markdown("*alpha*\n")
            .keys("escape")
            .expect(Check::ToolbarShown(true)),
        Scenario::new("a_placeholder_in_an_empty_block", &[86], "")
            .typed("# ")
            .expect(Check::Kind(0, "heading"))
            .expect(Check::Custom("a hint", placeholder_shown))
            .shot("placeholder"),
        Scenario::new("find_shades_and_steps_through_matches", &[87], "cat\n\nconcat\n\ndog\n")
            .keys("secondary-f")
            .typed("cat")
            .expect(Check::Found(2))
            .shot("find")
            .keys("enter")
            .expect(Check::Selected("cat".to_owned()))
            .keys("escape")
            .expect(Check::Selected("cat".to_owned())),
        Scenario::new("replace_all_is_one_undo_step", &[88], "cat\n\nconcat\n\ndog\n")
            .keys("secondary-f")
            .typed("cat")
            .then(Step::View("a click in the replace field, and dog typed", replace_with_dog))
            .click(Target::Replace(ReplaceButton::All))
            .markdown("dog\n\ncondog\n\ndog\n")
            .keys("escape secondary-z")
            .markdown("cat\n\nconcat\n\ndog\n"),
        Scenario::new("read_only_takes_no_edits", &[91], "fixed\n")
            .then(Step::Preset(Preset::ReadOnly))
            .click(Target::End(0))
            .typed("x")
            .keys("enter backspace secondary-z")
            .markdown("fixed\n")
            .click(Target::Handle(0))
            .expect(Check::BlockMenuOpen(false)),
        Scenario::new("compact_offers_fewer_types", &[91], "")
            .then(Step::Preset(Preset::Compact))
            .typed("/")
            .expect(Check::Custom("compact kinds only", compact_menu_is_short)),
        Scenario::new("only_rows_in_view_are_drawn", &[93], many(400))
            .expect(Check::Custom("few drawn", few_drawn))
            .keys("document-end")
            .expect(Check::Custom("few drawn at the end", few_drawn))
            .then(Step::Wheel(-400.))
            .expect(Check::Custom("few drawn after scrolling", few_drawn)),
    ]
}
