// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! More on images and files that come in: editors that take none, a
//! drop with no place, the upload queue, Retry and Remove, what a
//! clipboard brings in, and odd paths.

extern crate ui as gpui;

mod common;

#[path = "support/files_host.rs"]
mod files_host;

use std::path::{Path, PathBuf};

use common::{blocks, keys, markdown, open, settle};
use editor_gpui::host::Source;
use editor_gpui::{MOST_UPLOADS, Preset, UploadStatus, clipboard_files, path_file};
use editor_model::kinds;
use files_host::*;
use ui::{ClipboardEntry, ClipboardItem, FileDropEvent, TestAppContext};

#[ui::test]
fn a_drag_shows_no_line_where_files_cannot_go(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "One\n\nTwo\n");
    let fake = hosted(&view, cx);
    let second = blocks(&view, cx)[1];
    for preset in [Preset::Compact, Preset::ReadOnly] {
        view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.set_preset(preset, cx)));
        settle(cx);
        let at = over(&view, second, cx);
        cx.simulate_event(FileDropEvent::Entered { position: at, paths: paths(&["p.png"]) });
        settle(cx);
        assert_eq!(view.read_with(cx, |view, _| view.file_drop_place()), None);
        assert_eq!(view.read_with(cx, |view, _| view.drop_line_bounds()), None);
        cx.simulate_event(FileDropEvent::Submit { position: at });
        settle(cx);
        assert_eq!(markdown(&view, cx), "One\n\nTwo\n");
    }
    assert!(fake.files().is_empty());
}

#[ui::test]
fn a_drop_with_no_place_brings_nothing_in(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "One\n");
    let fake = hosted(&view, cx);
    keys(cx, "document-end");
    let dropped = [PathBuf::from("/in/p.png")];
    let took = view.update(cx, |view, cx| view.drop_files(&dropped, None, cx));
    settle(cx);
    assert!(!took);
    assert_eq!(markdown(&view, cx), "One\n", "not at the caret either");
    assert!(fake.files().is_empty());
}

#[ui::test]
fn uploads_past_the_limit_wait_their_turn(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "Hi\n");
    let fake = hosted(&view, cx);
    keys(cx, "document-end");
    let names: Vec<String> = (0..MOST_UPLOADS + 4).map(|n| format!("f{n}.txt")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    paste(vec![ClipboardEntry::ExternalPaths(paths(&names))], cx);
    assert_eq!(fake.files().len(), MOST_UPLOADS);
    let last = *blocks(&view, cx).iter().rev().nth(1).unwrap();
    let waiting = view.read_with(cx, |view, _| view.upload_status(last));
    assert_eq!(waiting, Some(UploadStatus::Waiting));

    for index in 0..3 {
        fake.give(index, &format!("r{index}"), cx);
    }
    assert_eq!(fake.files().len(), MOST_UPLOADS + 3, "the next ones start");
    assert!((3..MOST_UPLOADS + 3).all(|index| !fake.dropped(index)), "none is dropped");
    fake.give(3, "r3", cx);
    let names: Vec<String> = fake.files().into_iter().map(|(name, _, _)| name).collect();
    let expected: Vec<String> = (0..MOST_UPLOADS + 4).map(|n| format!("f{n}.txt")).collect();
    assert_eq!(names, expected, "each in its turn, in order");
}

#[ui::test]
fn a_failed_paste_can_be_tried_again_or_removed(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "Hi\n");
    let fake = hosted(&view, cx);
    keys(cx, "document-end");
    paste(vec![png(vec![1, 2])], cx);
    let image = blocks(&view, cx)[1];
    fake.fail(0, cx);
    let status = |cx: &mut ui::VisualTestContext| view.read_with(cx, |v, _| v.upload_status(image));
    assert_eq!(status(cx), Some(UploadStatus::Failed));

    assert!(view.update(cx, |view, cx| view.retry_upload(image, cx)));
    settle(cx);
    let files = fake.files();
    assert_eq!(files.len(), 2);
    assert_eq!(files[1], files[0], "the same image again");
    fake.fail(1, cx);
    assert_eq!(status(cx), Some(UploadStatus::Failed));

    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            let remove = editor_commands::Edit::new().remove_block(image);
            state.apply_edit(Some(image), |_| Some(remove), cx)
        })
    });
    settle(cx);
    assert!(!blocks(&view, cx).contains(&image));
    assert_eq!(status(cx), None);
    // The paragraph to type in after it stays.
    assert_eq!(kinds_of(&view, cx), [kinds::PARAGRAPH, kinds::PARAGRAPH]);
}

#[ui::test]
fn files_win_over_text_and_a_copy_from_the_editor_pastes_as_before(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "Hi\n");
    let fake = hosted(&view, cx);
    keys(cx, "document-end");
    let entries = vec![
        ClipboardEntry::String("words".to_owned().into()),
        png(vec![7]),
        ClipboardEntry::ExternalPaths(paths(&["a.txt"])),
    ];
    paste(entries, cx);
    assert_eq!(kinds_of(&view, cx), [kinds::PARAGRAPH, kinds::FILE, kinds::PARAGRAPH]);
    assert_eq!(fake.files().len(), 1);
    assert_eq!(fake.files()[0].2, Source::Path("/in/a.txt".into()));

    // The editor's own copy, with an image beside it, pastes as text.
    keys(cx, "secondary-z document-start shift-end secondary-c");
    let mut item = cx.read_from_clipboard().expect("copied");
    assert!(item.metadata().is_some());
    item.entries.push(png(vec![8]));
    cx.write_to_clipboard(item);
    keys(cx, "document-end secondary-v");
    assert_eq!(markdown(&view, cx), "HiHi\n");
    assert_eq!(fake.files().len(), 1, "the image is not sent");
}

#[ui::test]
fn a_zero_byte_image_or_an_empty_list_changes_nothing(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "Hi\n");
    let fake = hosted(&view, cx);
    keys(cx, "document-end");
    paste(vec![png(Vec::new())], cx);
    paste(vec![ClipboardEntry::ExternalPaths(paths(&[]))], cx);
    assert_eq!(markdown(&view, cx), "Hi\n");
    assert!(fake.files().is_empty());
}

#[test]
fn odd_paths_are_named_and_typed_without_being_read() {
    let root = path_file(Path::new("/"));
    assert_eq!((root.name.as_str(), root.mime.as_str()), ("file", "application/octet-stream"));
    assert_eq!(root.source, Source::Path("/".into()));
    let bare = path_file(Path::new("/in/README"));
    assert_eq!((bare.name.as_str(), bare.mime.as_str()), ("README", "application/octet-stream"));
    let upper = path_file(Path::new("/in/photo.JPEG"));
    assert_eq!(upper.mime, "image/jpeg");
}

#[cfg(unix)]
#[test]
fn a_name_that_is_not_utf8_is_read_lossily() {
    use std::os::unix::ffi::OsStrExt as _;
    let name = std::ffi::OsStr::from_bytes(b"caf\xe9.png");
    let file = path_file(&Path::new("/in").join(name));
    assert_eq!((file.name.as_str(), file.mime.as_str()), ("caf\u{fffd}.png", "image/png"));
}

#[test]
fn what_a_clipboard_brings_in() {
    let item = |entries| ClipboardItem { entries };
    assert!(clipboard_files(&item(vec![ClipboardEntry::ExternalPaths(paths(&[]))])).is_empty());
    assert!(clipboard_files(&item(vec![png(Vec::new())])).is_empty(), "zero bytes");
    let text_beside = vec![ClipboardEntry::String("t".to_owned().into()), png(vec![1])];
    assert!(clipboard_files(&item(text_beside)).is_empty(), "text wins over images");
    let empty_text = vec![ClipboardEntry::String(String::new().into()), png(vec![1])];
    assert_eq!(clipboard_files(&item(empty_text)).len(), 1, "empty text is no text");
}
