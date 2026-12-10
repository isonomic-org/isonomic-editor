// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Dates in text, in a headless window with a fixed calendar and no
//! host: the mention menu offers today, tomorrow, yesterday and a typed
//! date; a date is drawn readable, the caret passes over it as one
//! character, and it survives copy, paste and undo.

extern crate ui as gpui;

mod common;

use std::rc::Rc;

use common::{blocks, keys, markdown, open, settle, type_text};
use editor_gpui::extend::{BlockViews, FixedCalendar};
use editor_gpui::{EditorView, NAMED_DAYS, date_hits};
use editor_model::{Content, Date, Position, PropValue, date_of};
use ui::{Entity, TestAppContext, VisualTestContext};

fn day(y: u16, m: u8, d: u8) -> Date {
    Date::day(y, m, d).unwrap()
}

/// An editor whose today is 9 Dec 2026, with no host.
fn dated<'a>(
    cx: &'a mut TestAppContext,
    text: &str,
) -> (Entity<EditorView>, &'a mut VisualTestContext, FixedCalendar) {
    let (view, cx) = open(cx, text);
    let calendar = FixedCalendar::new(day(2026, 12, 9));
    let views = BlockViews::default().with_calendar(Rc::new(calendar.clone()));
    view.update(cx, |view, cx| view.set_views(views, cx));
    settle(cx);
    (view, cx, calendar)
}

fn offered(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Vec<(String, Option<String>)> {
    view.read_with(cx, |view, cx| {
        let state = view.state().read(cx);
        let hits = state.mention_menu().map(|menu| menu.hits.clone()).unwrap_or_default();
        hits.into_iter().map(|hit| (hit.label, hit.detail)).collect()
    })
}

/// The dates in the first block, in order.
fn dates(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Vec<Date> {
    view.read_with(cx, |view, cx| {
        let doc = view.state().read(cx).snapshot();
        let Content::Inline(text) = &doc.get(doc.flat()[0]).unwrap().content else { return vec![] };
        text.spans().filter_map(|(_, run)| run.atom.as_ref().and_then(date_of)).collect()
    })
}

fn drawn(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> String {
    let first = blocks(view, cx)[0];
    view.read_with(cx, |view, cx| view.drawn_text(first, cx)).unwrap()
}

#[test]
fn the_menu_offers_named_days_and_a_typed_date() {
    let today = day(2026, 12, 31);
    let all: Vec<(String, Option<String>)> =
        date_hits("", today).into_iter().map(|hit| (hit.id, hit.detail)).collect();
    assert_eq!(
        all,
        [
            ("2026-12-31".to_owned(), Some("Today".to_owned())),
            ("2027-01-01".into(), Some("Tomorrow".into())),
            ("2026-12-30".into(), Some("Yesterday".into())),
        ]
    );
    assert_eq!(NAMED_DAYS.len(), 3);
    let ids = |query: &str| -> Vec<String> {
        date_hits(query, today).into_iter().map(|hit| hit.id).collect()
    };
    assert_eq!(ids("TOM"), ["2027-01-01"]);
    assert_eq!(ids("t"), ["2026-12-31", "2027-01-01"]);
    assert_eq!(ids("2027-02-03"), ["2027-02-03"]);
    assert_eq!(ids("2027-02-03 07:45"), ["2027-02-03T07:45"]);
    assert_eq!(ids("2027-02-03T07:45"), ["2027-02-03T07:45"]);
    assert_eq!(ids("2026-12-31"), ["2026-12-31"], "the same day is offered once");
    for nothing in ["ada", "2027-02-30", "2027-02-03 7:45", "tomorrow!"] {
        assert!(ids(nothing).is_empty(), "{nothing:?}");
    }
    let last = Date::day(9999, 12, 31).unwrap();
    assert_eq!(date_hits("tom", last).len(), 0, "no day after the last");
}

#[ui::test]
fn a_date_goes_in_without_a_host_and_undo_takes_it_out(cx: &mut TestAppContext) {
    let (view, cx, _) = dated(cx, "Due\n");
    keys(cx, "document-end");
    type_text(cx, " @");
    let labels: Vec<String> = offered(&view, cx).into_iter().map(|(label, _)| label).collect();
    assert_eq!(labels, ["9 Dec 2026", "10 Dec 2026", "8 Dec 2026"]);
    type_text(cx, "tom");
    assert_eq!(offered(&view, cx), [("10 Dec 2026".to_owned(), Some("Tomorrow".to_owned()))]);
    keys(cx, "enter");
    assert_eq!(dates(&view, cx), [day(2026, 12, 10)]);
    assert_eq!(drawn(&view, cx), "Due 10 Dec 2026 ");
    assert_eq!(markdown(&view, cx), "Due @2026-12-10\n");
    // The saved label is the readable form.
    let label = view.read_with(cx, |view, cx| {
        let doc = view.state().read(cx).snapshot();
        let Content::Inline(text) = &doc.get(doc.flat()[0]).unwrap().content else { panic!() };
        let atom = text.spans().find_map(|(_, run)| run.atom.clone()).unwrap();
        atom.attrs.get("label").cloned()
    });
    assert_eq!(label, Some(PropValue::Text("10 Dec 2026".into())));
    keys(cx, "secondary-z");
    assert_eq!(markdown(&view, cx), "Due @tom\n");
    assert!(dates(&view, cx).is_empty());
}

#[ui::test]
fn a_typed_date_and_time_go_in(cx: &mut TestAppContext) {
    let (view, cx, calendar) = dated(cx, "At\n");
    keys(cx, "document-end");
    type_text(cx, " @2027-01-05 09:30");
    assert_eq!(offered(&view, cx), [("5 Jan 2027, 09:30".to_owned(), None)]);
    keys(cx, "enter");
    assert_eq!(dates(&view, cx), [day(2027, 1, 5).at(9, 30).unwrap()]);
    assert_eq!(drawn(&view, cx), "At 5 Jan 2027, 09:30 ");

    // Today is the calendar's.
    calendar.set(day(2027, 3, 1));
    type_text(cx, "@yes");
    assert_eq!(offered(&view, cx), [("28 Feb 2027".to_owned(), Some("Yesterday".to_owned()))]);
    keys(cx, "escape");
}

#[ui::test]
fn the_caret_passes_over_a_date_as_one_character(cx: &mut TestAppContext) {
    let (view, cx, _) = dated(cx, "On\n");
    keys(cx, "document-end");
    type_text(cx, " @to");
    keys(cx, "enter");
    let first = blocks(&view, cx)[0];
    let text = view.read_with(cx, |view, cx| {
        view.state().read(cx).snapshot().get(first).unwrap().content.text().to_owned()
    });
    // "On " then the date's one character, then a space.
    let (before, after) = (3, 3 + editor_model::ATOM_CHAR.len_utf8());
    let point = |at| view.read_with(cx, |view, _| view.caret_point(Position::new(first, at)));
    let (start, end) = (point(before).unwrap(), point(after).unwrap());
    assert!(end.x > start.x, "the date is drawn wide");
    for at in (0..=text.len()).filter(|at| editor_model::is_grapheme_boundary(&text, *at)) {
        let found = view.read_with(cx, |view, cx| {
            let point = view.caret_point(Position::new(first, at))?;
            view.position_at(point, cx)
        });
        assert_eq!(found.map(|p| p.offset), Some(at), "at {at}");
    }
    keys(cx, "document-start end left left");
    let head = view.read_with(cx, |view, cx| view.state().read(cx).head().unwrap().offset);
    assert_eq!(head, before, "one step over the date");
}

#[ui::test]
fn a_copied_date_pastes_as_a_date(cx: &mut TestAppContext) {
    let (view, cx, _) = dated(cx, "On\n");
    keys(cx, "document-end");
    type_text(cx, " @today");
    keys(cx, "enter");
    keys(cx, "secondary-a secondary-c");
    let copied = cx.read_from_clipboard().and_then(|item| item.text()).unwrap();
    assert_eq!(copied, "On @2026-12-09\n");
    keys(cx, "document-end secondary-v");
    assert_eq!(dates(&view, cx), [day(2026, 12, 9), day(2026, 12, 9)]);

    // As Markdown text from elsewhere, a date reads as a date.
    cx.write_to_clipboard(ui::ClipboardItem::new_string(" @2027-07-04".to_owned()));
    keys(cx, "document-end secondary-v");
    assert_eq!(dates(&view, cx).last(), Some(&day(2027, 7, 4)));
}
