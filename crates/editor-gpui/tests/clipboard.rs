// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The clipboard: the typed payload and HTML copied with the text, HTML
//! from elsewhere, and paste as plain text.

extern crate ui as gpui;

mod common;

use common::{blocks, keys, markdown, open, settle};
use editor_gpui::EditorView;
use editor_model::{BlockId, Content};
use ui::{ClipboardItem, Entity, TestAppContext, VisualTestContext};

fn color_at(
    view: &Entity<EditorView>,
    id: BlockId,
    at: usize,
    cx: &mut VisualTestContext,
) -> Option<String> {
    view.read_with(cx, |view, cx| match &view.state().read(cx).snapshot().get(id)?.content {
        Content::Inline(text) => text.marks_at(at).color.clone(),
        _ => None,
    })
}

fn texts(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Vec<String> {
    view.read_with(cx, |view, cx| {
        let doc = view.state().read(cx).snapshot();
        doc.flat().iter().map(|id| doc.get(*id).unwrap().content.text().to_owned()).collect()
    })
}

#[ui::test]
fn copy_attaches_the_typed_payload_and_paste_reads_it(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "alpha\n\nbeta\n");
    let first = blocks(&view, cx)[0];
    keys(cx, "shift-end");
    view.update(cx, |view, cx| view.press_color(Some("green"), cx));
    settle(cx);
    keys(cx, "secondary-c");

    // The text is Markdown, which keeps the color as a tag; so does the payload.
    let item = cx.read_from_clipboard().expect("copied");
    assert_eq!(item.text().as_deref(), Some("<span data-color=\"green\">alpha</span>\n"));
    let payload = item.metadata().expect("a payload").clone();
    assert!(payload.contains("isonomic.doc/1") && payload.contains("green"), "{payload}");

    keys(cx, "down end secondary-v");
    let ids = blocks(&view, cx);
    assert_eq!(texts(&view, cx), ["alpha", "betaalpha"]);
    assert_eq!(color_at(&view, ids[1], 6, cx).as_deref(), Some("green"), "the color came along");
    assert_eq!(color_at(&view, ids[1], 2, cx), None);
    assert_eq!(ids[0], first);

    // Cut attaches it too.
    keys(cx, "up home shift-end secondary-x");
    let item = cx.read_from_clipboard().expect("cut");
    assert!(item.metadata().is_some_and(|payload| payload.contains("green")));
}

#[ui::test]
fn whole_blocks_paste_from_the_payload_with_fresh_ids(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "- one\n- two\n\nend\n");
    keys(cx, "secondary-a secondary-a secondary-a secondary-c");
    let before = blocks(&view, cx);
    keys(cx, "document-end secondary-v");
    let after = blocks(&view, cx);
    assert_eq!(after.len(), before.len() * 2, "{:?}", markdown(&view, cx));
    let mut unique = after.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), after.len(), "no ID is used twice");
}

#[ui::test]
fn a_payload_that_does_not_read_falls_back_to_the_markdown(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "start\n");
    keys(cx, "end");
    let payloads = [
        "not json",
        "{\"format\":\"other/9\",\"blocks\":[]}",
        "{\"format\":\"isonomic.doc/1\",\"blocks\":[]}",
    ];
    for payload in payloads {
        cx.write_to_clipboard(ClipboardItem::new_string_with_metadata(
            " **x**".to_owned(),
            payload.to_owned(),
        ));
        keys(cx, "secondary-v");
    }
    assert_eq!(markdown(&view, cx), "start**xxx**\n", "read as Markdown each time");
}

#[ui::test]
fn paste_as_plain_text_makes_a_paragraph_of_each_line(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "start\n");
    keys(cx, "end");
    // Markdown and a payload both, and neither is read.
    cx.write_to_clipboard(ClipboardItem::new_string_with_metadata(
        "# not a heading\n- not a list\n**not bold**".to_owned(),
        "{\"format\":\"isonomic.doc/1\",\"blocks\":[]}".to_owned(),
    ));
    keys(cx, "secondary-shift-v");
    // More than one line goes in as paragraphs after this one.
    assert_eq!(texts(&view, cx), ["start", "# not a heading", "- not a list", "**not bold**"]);
    let kinds: Vec<String> = view.read_with(cx, |view, cx| {
        let doc = view.state().read(cx).snapshot();
        doc.flat().iter().map(|id| doc.get(*id).unwrap().kind.as_str().to_owned()).collect()
    });
    assert!(kinds.iter().all(|kind| kind == "paragraph"), "{kinds:?}");
    // One undo step takes the whole paste away.
    keys(cx, "secondary-z");
    assert_eq!(texts(&view, cx), ["start"]);
}

#[ui::test]
fn text_pasted_into_a_code_block_goes_in_as_written(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "```\nab\n```\n");
    keys(cx, "end");
    cx.write_to_clipboard(ClipboardItem::new_string("**x**\r\n- y".to_owned()));
    keys(cx, "secondary-v");
    assert_eq!(texts(&view, cx), ["ab**x**\n- y"], "no Markdown is read");
    // As plain text too: the lines stay in the block.
    cx.write_to_clipboard(ClipboardItem::new_string("\none\ntwo".to_owned()));
    keys(cx, "secondary-shift-v");
    assert_eq!(texts(&view, cx), ["ab**x**\n- y\none\ntwo"]);
    keys(cx, "secondary-z");
    assert_eq!(texts(&view, cx), ["ab**x**\n- y"], "one undo step per paste");
}

#[ui::test]
fn copy_puts_html_beside_the_text_and_payload(cx: &mut TestAppContext) {
    let (_view, cx) = open(cx, "# Title\n\nsome **bold** text\n");
    keys(cx, "secondary-a secondary-a secondary-a secondary-c");
    let item = cx.read_from_clipboard().expect("copied");
    assert!(item.metadata().is_some(), "the payload is still there");
    let html = cx.update(|_, cx| ui::base::read_clipboard_html(cx)).expect("html");
    assert!(html.contains("<h1") && html.contains("<strong>bold</strong>"), "{html}");
    // A later copy without HTML takes it away.
    cx.write_to_clipboard(ClipboardItem::new_string("other".to_owned()));
    assert_eq!(cx.update(|_, cx| ui::base::read_clipboard_html(cx)), None);
}

#[ui::test]
fn html_from_elsewhere_pastes_through_the_allow_list(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "start\n");
    keys(cx, "end");
    cx.update(|_, cx| {
        let item = ClipboardItem::new_string("fallback".to_owned());
        ui::base::write_clipboard_html(item, "<h2>Head</h2><p>one <b>two</b></p>", cx);
    });
    keys(cx, "secondary-v");
    let md = markdown(&view, cx);
    assert!(md.contains("## Head") && md.contains("one **two**"), "{md}");
    assert!(!md.contains("fallback"), "the HTML is read, not the text: {md}");
}

#[ui::test]
fn html_that_holds_nothing_falls_back_to_the_text(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "start\n");
    keys(cx, "end");
    cx.update(|_, cx| {
        let item = ClipboardItem::new_string(" **x**".to_owned());
        ui::base::write_clipboard_html(item, "<span></span>", cx);
    });
    keys(cx, "secondary-v");
    assert_eq!(markdown(&view, cx), "start**x**\n");
}
