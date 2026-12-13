// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The insert menu shows its rows under group headers; the keys step
//! over the headers from the last row of one group to the first of the
//! next.

extern crate ui as gpui;

mod common;

use common::{keys, markdown, open, settle, type_text};
use editor_blocks::{ADVANCED_GROUP, BASIC_GROUP};
use editor_gpui::{EditorView, InsertMenu};
use ui::{Entity, TestAppContext, VisualTestContext};

fn menu(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Option<InsertMenu> {
    view.read_with(cx, |view, cx| view.state().read(cx).insert_menu().cloned())
}

#[ui::test]
fn rows_sit_under_their_headers_and_the_keys_cross_them(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "");
    type_text(cx, "/");
    settle(cx);
    let open_menu = menu(&view, cx).expect("the menu opens");
    // With no host there are no media rows, so no Media header.
    assert_eq!(open_menu.groups(), [BASIC_GROUP, ADVANCED_GROUP]);
    assert!(view.read_with(cx, |view, _| view.menu_bounds()).is_some(), "the menu is drawn");

    // Down from the last basic row selects the first advanced one.
    let basic = open_menu.entries.iter().filter(|entry| entry.header() == BASIC_GROUP).count();
    keys(cx, &vec!["down"; basic].join(" "));
    let stepped = menu(&view, cx).unwrap();
    let chosen = &stepped.entries[stepped.selected];
    assert_eq!((chosen.header(), chosen.title), (ADVANCED_GROUP, "Code"));
    keys(cx, "enter");
    type_text(cx, "x");
    assert_eq!(markdown(&view, cx), "```\nx\n```\n");
}

#[ui::test]
fn a_query_keeps_the_headers_of_what_it_finds(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "");
    type_text(cx, "/");
    type_text(cx, "head");
    let found = menu(&view, cx).unwrap();
    assert_eq!(found.groups(), [BASIC_GROUP, ADVANCED_GROUP], "headings, then toggle headings");
}
