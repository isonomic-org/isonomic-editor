// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Images, files and bookmarks through the host: files dropped from
//! outside, images pasted, a pasted address, and what a host with no
//! capabilities does.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use common::{blocks, keys, markdown, open, selection, settle};
use editor_gpui::{
    EditorEvent, EditorView, FileRef, FileSource, Host, HostError, HostTask, ImageLoad,
    IncomingFile, Preset, file_size,
};
use editor_model::{BlockId, PropValue, Selection, kinds};
use ui::{
    App, ClipboardEntry, ClipboardItem, Entity, ExternalPaths, FileDropEvent, Image, ImageFormat,
    Modifiers, TestAppContext, VisualTestContext, point, px,
};

/// A host that keeps every file it is given and notes what it is asked.
#[derive(Default)]
struct Notes {
    kept: Mutex<Vec<IncomingFile>>,
    opened: Mutex<Vec<String>>,
}

#[derive(Clone, Default)]
struct Keeper(Arc<Notes>);

impl std::ops::Deref for Keeper {
    type Target = Notes;
    fn deref(&self) -> &Notes {
        &self.0
    }
}

impl Host for Keeper {
    fn resolve_image(&self, src: &str) -> ImageLoad {
        match src {
            "kept:loading.png" => ImageLoad::Loading,
            _ => ImageLoad::Unavailable,
        }
    }

    fn store_file(&self, file: IncomingFile) -> HostTask<Result<FileRef, HostError>> {
        let name = file.name.clone();
        let image = name.ends_with(".png");
        self.kept.lock().unwrap().push(file);
        let kept = FileRef { src: format!("kept:{name}"), name, size: 2048, image };
        Box::pin(std::future::ready(Ok(kept)))
    }

    fn open_link(&self, url: &str, _: &mut App) {
        self.opened.lock().unwrap().push(url.to_owned());
    }
}

fn with_keeper(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Keeper {
    let keeper = Keeper::default();
    let host: Arc<dyn Host> = Arc::new(keeper.clone());
    view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.set_host(host, cx)));
    settle(cx);
    keeper
}

fn kind_of(view: &Entity<EditorView>, id: BlockId, cx: &mut VisualTestContext) -> String {
    view.read_with(cx, |view, cx| {
        view.state().read(cx).snapshot().get(id).map(|b| b.kind.as_str().to_owned())
    })
    .unwrap_or_default()
}

fn prop(
    view: &Entity<EditorView>,
    id: BlockId,
    key: &str,
    cx: &mut VisualTestContext,
) -> PropValue {
    view.read_with(cx, |view, cx| {
        let doc = view.state().read(cx).snapshot();
        doc.get(id).and_then(|block| block.props.get(key).cloned())
    })
    .unwrap_or(PropValue::Null)
}

fn drop_files(at: ui::Point<ui::Pixels>, names: &[&str], cx: &mut VisualTestContext) {
    let paths =
        ExternalPaths(names.iter().map(|name| PathBuf::from(format!("/in/{name}"))).collect());
    cx.simulate_event(FileDropEvent::Entered { position: at, paths });
    cx.simulate_event(FileDropEvent::Submit { position: at });
    settle(cx);
}

#[ui::test]
fn dropped_files_go_to_the_host_and_become_blocks(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "one\n\ntwo\n");
    let keeper = with_keeper(&view, cx);
    let ids = blocks(&view, cx);
    // Over the bottom half of the first row: after it, in order.
    let row = view.read_with(cx, |view, _| view.leaf_bounds(ids[0])).unwrap();
    let at = point(row.origin.x + px(4.), row.origin.y + row.size.height * 0.75);
    drop_files(at, &["photo.png", "notes.pdf"], cx);

    let kept = keeper.kept.lock().unwrap().clone();
    assert_eq!(kept.len(), 2, "both went to the host");
    assert_eq!(kept[0].source, FileSource::Path(PathBuf::from("/in/photo.png")));
    assert_eq!(kept[1].name, "notes.pdf");
    let now = blocks(&view, cx);
    assert_eq!(now.len(), 4);
    assert_eq!((now[0], now[3]), (ids[0], ids[1]), "between the rows, in order");
    assert_eq!(kind_of(&view, now[1], cx), kinds::IMAGE);
    assert_eq!(prop(&view, now[1], "src", cx), PropValue::Text("kept:photo.png".into()));
    assert_eq!(kind_of(&view, now[2], cx), kinds::FILE);
    assert_eq!(prop(&view, now[2], "name", cx), PropValue::Text("notes.pdf".into()));
    assert_eq!(prop(&view, now[2], "size", cx), PropValue::Int(2048));
    assert_eq!(selection(&view, cx), Selection::Blocks(vec![now[2]]), "the last is selected");
    // Both are drawn, the image as a placeholder the host cannot fill.
    for id in [now[1], now[2]] {
        assert!(view.read_with(cx, |view, _| view.row_bounds(id)).is_some());
    }
    keys(cx, "secondary-z");
    assert_eq!(blocks(&view, cx).len(), 3, "each block is its own undo step");
    keys(cx, "secondary-z");
    assert_eq!(markdown(&view, cx), "one\n\ntwo\n");
}

#[ui::test]
fn a_host_with_no_capabilities_refuses_files_and_says_so(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "one\n");
    let state = view.read_with(cx, |view, _| view.state().clone());
    let heard: Rc<RefCell<Vec<EditorEvent>>> = Rc::default();
    let log = heard.clone();
    let _subscription = cx.update(|_, cx| {
        cx.subscribe(&state, move |_, event: &EditorEvent, _| log.borrow_mut().push(event.clone()))
    });
    let ids = blocks(&view, cx);
    let row = view.read_with(cx, |view, _| view.leaf_bounds(ids[0])).unwrap();
    drop_files(row.center(), &["photo.png"], cx);
    assert_eq!(markdown(&view, cx), "one\n", "nothing was made");
    let refused =
        EditorEvent::FileRefused { name: "photo.png".into(), error: HostError::Unsupported };
    assert_eq!(heard.borrow().as_slice(), [refused]);
}

#[ui::test]
fn a_pasted_image_goes_to_the_host(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "one\n");
    let keeper = with_keeper(&view, cx);
    keys(cx, "end");
    let image = Image::from_bytes(ImageFormat::Png, vec![1, 2, 3]);
    cx.write_to_clipboard(ClipboardItem { entries: vec![ClipboardEntry::Image(image)] });
    keys(cx, "secondary-v");
    settle(cx);
    let kept = keeper.kept.lock().unwrap().clone();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].mime.as_deref(), Some("image/png"));
    assert_eq!(kept[0].source, FileSource::Bytes(vec![1, 2, 3].into()));
    let ids = blocks(&view, cx);
    assert_eq!(kind_of(&view, ids[1], cx), kinds::IMAGE);
    assert_eq!(prop(&view, ids[1], "alt", cx), PropValue::Text("pasted.png".into()));
}

#[ui::test]
fn a_pasted_address_in_an_empty_paragraph_is_a_bookmark(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "one\n\ntwo\n");
    let keeper = with_keeper(&view, cx);
    let url = "https://example.org/page";
    // In text it is a link's text as before.
    keys(cx, "end");
    view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.paste(url, cx)));
    settle(cx);
    assert_eq!(markdown(&view, cx), format!("one{url}\n\ntwo\n"));
    keys(cx, "secondary-z");

    // In an empty paragraph it becomes a bookmark, one undo step.
    keys(cx, "end enter");
    let empty = blocks(&view, cx)[1];
    view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.paste(url, cx)));
    settle(cx);
    assert_eq!(kind_of(&view, empty, cx), kinds::BOOKMARK);
    assert_eq!(prop(&view, empty, "url", cx), PropValue::Text(url.into()));

    // Its card opens the address through the host.
    let card = view.read_with(cx, |view, _| view.row_bounds(empty)).unwrap();
    cx.simulate_click(point(card.center().x, card.center().y), Modifiers::none());
    settle(cx);
    assert_eq!(keeper.opened.lock().unwrap().as_slice(), [url.to_owned()]);
    keys(cx, "secondary-z");
    assert_eq!(kind_of(&view, empty, cx), kinds::PARAGRAPH);
}

#[ui::test]
fn a_file_card_opens_through_the_host_and_an_image_may_still_load(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "one\n");
    let keeper = with_keeper(&view, cx);
    let file = FileRef {
        src: "https://files.example.org/a.pdf".into(),
        name: "a.pdf".into(),
        size: 10,
        image: false,
    };
    let loading = FileRef {
        src: "kept:loading.png".into(),
        name: "loading.png".into(),
        size: 0,
        image: true,
    };
    let ids = blocks(&view, cx);
    let (made, image) = view.update(cx, |view, cx| {
        view.state().update(cx, |s, cx| {
            let made = s.insert_file(Some(editor_commands::DropPlace::After(ids[0])), &file, cx);
            (made, s.insert_file(None, &loading, cx))
        })
    });
    settle(cx);
    let (made, image) = (made.unwrap(), image.unwrap());
    let card = view.read_with(cx, |view, _| view.row_bounds(made)).unwrap();
    cx.simulate_click(card.center(), Modifiers::none());
    settle(cx);
    assert_eq!(
        keeper.opened.lock().unwrap().as_slice(),
        ["https://files.example.org/a.pdf".to_owned()]
    );
    assert!(view.read_with(cx, |view, _| view.row_bounds(image)).is_some(), "drawn while loading");
    view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.media_ready(cx)));
    settle(cx);
}

#[test]
fn sizes_read_as_a_person_would_say_them() {
    assert_eq!(file_size(0), "0 B");
    assert_eq!(file_size(1023), "1023 B");
    assert_eq!(file_size(2048), "2.0 KB");
    assert_eq!(file_size(5 << 20), "5.0 MB");
    assert_eq!(file_size(u64::MAX), "17179869184.0 GB");
}

/// A host that keeps a file only when the test lets it.
#[derive(Clone, Default)]
struct Slow(Arc<Mutex<(bool, Option<std::task::Waker>)>>);

impl Slow {
    fn finish(&self) {
        let mut slot = self.0.lock().unwrap();
        slot.0 = true;
        if let Some(waker) = slot.1.take() {
            waker.wake();
        }
    }
}

impl Host for Slow {
    fn store_file(&self, file: IncomingFile) -> HostTask<Result<FileRef, HostError>> {
        let slot = self.0.clone();
        let kept =
            FileRef { src: format!("kept:{}", file.name), name: file.name, size: 1, image: false };
        Box::pin(std::future::poll_fn(move |cx| {
            let mut slot = slot.lock().unwrap();
            if slot.0 {
                return std::task::Poll::Ready(Ok(kept.clone()));
            }
            slot.1 = Some(cx.waker().clone());
            std::task::Poll::Pending
        }))
    }
}

#[ui::test]
fn a_file_kept_after_the_editor_stops_taking_files_makes_no_block(cx: &mut TestAppContext) {
    for preset in [Preset::Compact, Preset::ReadOnly] {
        let (view, cx) = open(cx, "one\n");
        let slow = Slow::default();
        let host: Arc<dyn Host> = Arc::new(slow.clone());
        let state = view.read_with(cx, |view, _| view.state().clone());
        state.update(cx, |s, cx| s.set_host(host, cx));
        let heard: Rc<RefCell<Vec<EditorEvent>>> = Rc::default();
        let log = heard.clone();
        let _subscription = cx.update(|_, cx| {
            cx.subscribe(&state, move |_, event: &EditorEvent, _| {
                log.borrow_mut().push(event.clone());
            })
        });
        let ids = blocks(&view, cx);
        let row = view.read_with(cx, |view, _| view.leaf_bounds(ids[0])).unwrap();
        drop_files(row.center(), &["notes.pdf"], cx);
        state.update(cx, |s, cx| s.set_preset(preset, cx));
        settle(cx);
        heard.borrow_mut().clear();
        slow.finish();
        settle(cx);
        assert_eq!(blocks(&view, cx), ids, "{preset:?}: nothing was made");
        let unused = FileRef {
            src: "kept:notes.pdf".into(),
            name: "notes.pdf".into(),
            size: 1,
            image: false,
        };
        assert!(heard.borrow().contains(&EditorEvent::FileUnused(unused)), "{preset:?}");
        // Called directly, it makes nothing either.
        let file =
            FileRef { src: "kept:a.pdf".into(), name: "a.pdf".into(), size: 1, image: false };
        assert_eq!(state.update(cx, |s, cx| s.insert_file(None, &file, cx)), None);
    }
}
