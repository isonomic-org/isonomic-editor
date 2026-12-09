// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Images and files pasted, or dropped from outside, through a fake
//! host and a fake clipboard, in a headless window: each makes an
//! empty block at the place of the paste or drop, one undo step for
//! all, and goes to the host; without a host nothing comes in.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::Arc;
use std::task::{Context, Poll, Waker};

use common::{blocks, keys, markdown, open, settle};
use editor_blocks::media;
use editor_commands::DropPlace;
use editor_gpui::host::{Host, HostError, HostFuture, Hosted, Incoming, Progress, Source, Stored};
use editor_gpui::{EditorView, MOST_FILES_IN, MOST_PASTED_BYTES, MOST_UPLOADS, Preset};
use editor_model::{BlockId, PropValue, kinds};
use ui::{
    App, ClipboardEntry, ClipboardItem, Entity, ExternalPaths, FileDropEvent, Image, ImageFormat,
    TestAppContext, VisualTestContext, point, px,
};

/// The answer to one `store`, given by the test when it likes.
#[derive(Default)]
struct Slot {
    result: Option<Result<Stored, HostError>>,
    waker: Option<Waker>,
}

struct Answer(Rc<RefCell<Slot>>);

impl Future for Answer {
    type Output = Result<Stored, HostError>;

    fn poll(self: Pin<&mut Self>, task: &mut Context<'_>) -> Poll<Self::Output> {
        let mut slot = self.0.borrow_mut();
        match slot.result.take() {
            Some(result) => Poll::Ready(result),
            None => {
                slot.waker = Some(task.waker().clone());
                Poll::Pending
            }
        }
    }
}

#[derive(Default)]
struct Fake {
    stores: RefCell<Vec<(Incoming, Rc<RefCell<Slot>>)>>,
}

impl Fake {
    fn files(&self) -> Vec<(String, String, Source)> {
        let stores = self.stores.borrow();
        stores.iter().map(|(f, _)| (f.name.clone(), f.mime.clone(), f.source.clone())).collect()
    }

    fn give(&self, index: usize, reference: &str, cx: &mut VisualTestContext) {
        let (file, slot) = self.stores.borrow()[index].clone();
        let waker = {
            let mut slot = slot.borrow_mut();
            slot.result = Some(Ok(Stored::new(reference, file.name, file.mime).bytes(3)));
            slot.waker.take()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
        settle(cx);
    }
}

struct Shared(Rc<Fake>);

impl Host for Shared {
    fn store(
        &self,
        file: Incoming,
        _: Progress,
        _: &mut App,
    ) -> HostFuture<Result<Stored, HostError>> {
        let slot = Rc::new(RefCell::new(Slot::default()));
        self.0.stores.borrow_mut().push((file, slot.clone()));
        Box::pin(Answer(slot))
    }
}

fn hosted(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Rc<Fake> {
    let fake = Rc::new(Fake::default());
    view.update(cx, |view, cx| view.set_host(Some(Hosted::new(Shared(fake.clone()))), cx));
    settle(cx);
    fake
}

fn png(bytes: Vec<u8>) -> ClipboardEntry {
    ClipboardEntry::Image(Image::from_bytes(ImageFormat::Png, bytes))
}

fn paths(names: &[&str]) -> ExternalPaths {
    ExternalPaths(names.iter().map(|name| PathBuf::from(format!("/in/{name}"))).collect())
}

fn paste(entries: Vec<ClipboardEntry>, cx: &mut VisualTestContext) {
    cx.write_to_clipboard(ClipboardItem { entries });
    keys(cx, "secondary-v");
}

/// Each block's type, and its reference when it has one.
fn shape(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Vec<(String, Option<String>)> {
    view.read_with(cx, |view, cx| {
        let doc = view.state().read(cx).snapshot();
        let reference = |id: BlockId| {
            let block = doc.get(id).unwrap();
            block.props.get(media::REFERENCE).and_then(PropValue::as_text).map(str::to_owned)
        };
        let flat = doc.flat().into_iter();
        flat.map(|id| (doc.get(id).unwrap().kind.to_string(), reference(id))).collect()
    })
}

fn kinds_of(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Vec<String> {
    shape(view, cx).into_iter().map(|(kind, _)| kind).collect()
}

#[ui::test]
fn a_pasted_image_goes_to_the_host_as_one_undo_step(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "Hi\n\nAfter\n");
    let fake = hosted(&view, cx);
    keys(cx, "document-start end");
    paste(vec![png(vec![1, 2, 3])], cx);
    assert_eq!(kinds_of(&view, cx), [kinds::PARAGRAPH, kinds::IMAGE, kinds::PARAGRAPH]);
    let bytes = Source::Bytes(Arc::from([1u8, 2, 3].as_slice()));
    assert_eq!(fake.files(), [("image.png".into(), "image/png".into(), bytes)]);

    fake.give(0, "ref-1", cx);
    assert_eq!(shape(&view, cx)[1], (kinds::IMAGE.to_owned(), Some("ref-1".to_owned())));
    // The reference was settled with no step of its own.
    keys(cx, "secondary-z");
    assert_eq!(kinds_of(&view, cx), [kinds::PARAGRAPH, kinds::PARAGRAPH]);
    assert_eq!(markdown(&view, cx), "Hi\n\nAfter\n");
}

#[ui::test]
fn an_empty_paragraph_takes_the_pasted_files_in_its_place(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "Hi\n");
    let fake = hosted(&view, cx);
    keys(cx, "document-end enter");
    assert_eq!(kinds_of(&view, cx), [kinds::PARAGRAPH, kinds::PARAGRAPH]);
    let mut item = vec![ClipboardEntry::ExternalPaths(paths(&["a.PNG", "notes.pdf"]))];
    item.push(ClipboardEntry::String("a.PNG notes.pdf".to_owned().into()));
    paste(item, cx);
    // The document still ends with a paragraph to type in.
    let after = [kinds::PARAGRAPH, kinds::IMAGE, kinds::FILE, kinds::PARAGRAPH];
    assert_eq!(kinds_of(&view, cx), after);
    let files = fake.files();
    assert_eq!((files[0].0.as_str(), files[0].1.as_str()), ("a.PNG", "image/png"));
    assert_eq!((files[1].0.as_str(), files[1].1.as_str()), ("notes.pdf", "application/pdf"));
    assert_eq!(files[1].2, Source::Path("/in/notes.pdf".into()), "the path, never its bytes");
    keys(cx, "secondary-z");
    assert_eq!(kinds_of(&view, cx), [kinds::PARAGRAPH, kinds::PARAGRAPH], "one step for both");
}

#[ui::test]
fn without_a_host_nothing_comes_in_and_text_pastes_as_before(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "Hi\n");
    keys(cx, "document-end");
    paste(vec![png(vec![1, 2, 3])], cx);
    assert_eq!(markdown(&view, cx), "Hi\n", "no host: an image does nothing");
    let item = vec![
        ClipboardEntry::ExternalPaths(paths(&["a.png"])),
        ClipboardEntry::String("a.png".to_owned().into()),
    ];
    paste(item, cx);
    assert_eq!(markdown(&view, cx), "Hia.png\n", "no host: the text is pasted");

    // With a host, text, and text beside an image, paste as text.
    let fake = hosted(&view, cx);
    let item = vec![ClipboardEntry::String("**b**".to_owned().into()), png(vec![9])];
    paste(item, cx);
    assert_eq!(markdown(&view, cx), "Hia.png**b**\n");
    assert!(fake.files().is_empty());
}

#[ui::test]
fn a_paste_brings_in_so_many_files_and_no_large_image(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "Hi\n");
    let fake = hosted(&view, cx);
    keys(cx, "document-end");
    paste(vec![png(vec![0; MOST_PASTED_BYTES + 1])], cx);
    assert_eq!(markdown(&view, cx), "Hi\n", "an image past the limit is left out");
    assert!(fake.files().is_empty());

    let names: Vec<String> = (0..MOST_FILES_IN + 5).map(|n| format!("f{n}.txt")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    paste(vec![ClipboardEntry::ExternalPaths(paths(&names))], cx);
    // Under the first paragraph, and a paragraph to type in after them.
    assert_eq!(blocks(&view, cx).len(), 2 + MOST_FILES_IN);
    assert_eq!(fake.files().len(), MOST_UPLOADS, "the others wait their turn");
}

#[ui::test]
fn a_read_only_or_compact_editor_takes_no_files(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "Hi\n");
    let fake = hosted(&view, cx);
    for preset in [Preset::ReadOnly, Preset::Compact] {
        view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.set_preset(preset, cx)));
        settle(cx);
        keys(cx, "document-end");
        paste(vec![png(vec![1])], cx);
        assert_eq!(markdown(&view, cx), "Hi\n");
    }
    assert!(fake.files().is_empty());
}

/// A point in the top half of `block`'s row.
fn over(
    view: &Entity<EditorView>,
    block: BlockId,
    cx: &mut VisualTestContext,
) -> ui::Point<ui::Pixels> {
    let bounds = view.read_with(cx, |view, _| view.row_bounds(block)).unwrap();
    point(bounds.center().x, bounds.origin.y + px(2.))
}

#[ui::test]
fn files_dropped_from_outside_go_where_the_line_shows(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "One\n\nTwo\n");
    let fake = hosted(&view, cx);
    let ids = blocks(&view, cx);
    let at = over(&view, ids[1], cx);
    cx.simulate_event(FileDropEvent::Entered { position: at, paths: paths(&["p.jpg", "q.zip"]) });
    settle(cx);
    let place = view.read_with(cx, |view, _| view.file_drop_place());
    assert_eq!(place, Some(DropPlace::Before(ids[1])));
    assert!(view.read_with(cx, |view, _| view.drop_line_bounds()).is_some(), "the line shows");

    cx.simulate_event(FileDropEvent::Submit { position: at });
    settle(cx);
    assert_eq!(
        kinds_of(&view, cx),
        [kinds::PARAGRAPH, kinds::IMAGE, kinds::FILE, kinds::PARAGRAPH]
    );
    assert!(view.read_with(cx, |view, _| view.drop_line_bounds()).is_none());
    let names: Vec<String> = fake.files().into_iter().map(|(name, _, _)| name).collect();
    assert_eq!(names, ["p.jpg", "q.zip"]);
    fake.give(1, "ref-q", cx);
    keys(cx, "secondary-z");
    assert_eq!(markdown(&view, cx), "One\n\nTwo\n", "the drop is one step");
}

#[ui::test]
fn files_that_leave_or_find_no_host_change_nothing(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "One\n\nTwo\n");
    let ids = blocks(&view, cx);
    let at = over(&view, ids[1], cx);
    // No host: no line, and nothing comes in.
    cx.simulate_event(FileDropEvent::Entered { position: at, paths: paths(&["p.png"]) });
    settle(cx);
    assert!(view.read_with(cx, |view, _| view.drop_line_bounds()).is_none());
    cx.simulate_event(FileDropEvent::Submit { position: at });
    settle(cx);
    assert_eq!(markdown(&view, cx), "One\n\nTwo\n");

    // With a host, files that leave the window change nothing.
    let fake = hosted(&view, cx);
    cx.simulate_event(FileDropEvent::Entered { position: at, paths: paths(&["p.png"]) });
    settle(cx);
    assert!(view.read_with(cx, |view, _| view.drop_line_bounds()).is_some());
    cx.simulate_event(FileDropEvent::Exited);
    settle(cx);
    assert!(view.read_with(cx, |view, _| view.drop_line_bounds()).is_none());
    assert_eq!(markdown(&view, cx), "One\n\nTwo\n");
    assert!(fake.files().is_empty());
}
