// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Images and files through a fake host, in a headless window: chosen
//! from the insert menu, kept by the host, settled into the block;
//! failures, retries, and blocks removed while their upload runs.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::collections::VecDeque;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::Arc;
use std::task::{Context, Poll, Waker};

use common::{blocks, keys, open, settle, type_text};
use editor_blocks::media;
use editor_gpui::extend::FaultKind;
use editor_gpui::host::{
    Host, HostError, HostFuture, Hosted, ImageLoad, Incoming, Pick, Progress, Source, Stored,
};
use editor_gpui::{EditorView, MOST_UPLOADS, UploadStatus};
use editor_model::{BlockId, PropValue, kinds};
use ui::{App, Entity, TestAppContext, VisualTestContext};

/// The answer to one `store`, given by the test when it likes.
#[derive(Default)]
struct Slot {
    result: Option<Result<Stored, HostError>>,
    waker: Option<Waker>,
    dropped: bool,
    panics: bool,
    panics_on_drop: bool,
}

struct Answer(Rc<RefCell<Slot>>);

impl Future for Answer {
    type Output = Result<Stored, HostError>;

    fn poll(self: Pin<&mut Self>, task: &mut Context<'_>) -> Poll<Self::Output> {
        let mut slot = self.0.borrow_mut();
        if slot.panics {
            drop(slot);
            panic!("the host's future fails");
        }
        match slot.result.take() {
            Some(result) => Poll::Ready(result),
            None => {
                slot.waker = Some(task.waker().clone());
                Poll::Pending
            }
        }
    }
}

impl Drop for Answer {
    fn drop(&mut self) {
        let panics = match self.0.try_borrow_mut() {
            Ok(mut slot) => {
                slot.dropped = true;
                slot.panics_on_drop
            }
            Err(_) => false,
        };
        if panics {
            panic!("the host's future fails when dropped");
        }
    }
}

/// A choice the test gives when it likes.
#[derive(Default)]
struct Held {
    files: Option<Vec<Incoming>>,
    waker: Option<Waker>,
}

struct HeldPick(Rc<RefCell<Held>>);

impl Future for HeldPick {
    type Output = Vec<Incoming>;

    fn poll(self: Pin<&mut Self>, task: &mut Context<'_>) -> Poll<Vec<Incoming>> {
        let mut held = self.0.borrow_mut();
        match held.files.take() {
            Some(files) => Poll::Ready(files),
            None => {
                held.waker = Some(task.waker().clone());
                Poll::Pending
            }
        }
    }
}

/// One `store` call: the file, its progress and its answer.
type StoreCall = (Incoming, Progress, Rc<RefCell<Slot>>);

/// A host that writes down what it is asked and answers as the test
/// says.
#[derive(Default)]
struct Fake {
    picks: RefCell<Vec<Pick>>,
    chosen: RefCell<VecDeque<Vec<Incoming>>>,
    stores: RefCell<Vec<StoreCall>>,
    images: RefCell<Vec<String>>,
    store_panics: std::cell::Cell<bool>,
    /// When set, picks wait for the test.
    held: RefCell<Option<Rc<RefCell<Held>>>>,
}

#[derive(Clone)]
struct Shared(Rc<Fake>);

impl Host for Shared {
    fn pick(&self, what: Pick, _: &mut App) -> HostFuture<Vec<Incoming>> {
        self.0.picks.borrow_mut().push(what);
        if let Some(held) = self.0.held.borrow().clone() {
            return Box::pin(HeldPick(held));
        }
        let files = self.0.chosen.borrow_mut().pop_front().unwrap_or_default();
        Box::pin(std::future::ready(files))
    }

    fn store(
        &self,
        file: Incoming,
        progress: Progress,
        _: &mut App,
    ) -> HostFuture<Result<Stored, HostError>> {
        if self.0.store_panics.get() {
            panic!("the host fails");
        }
        let slot = Rc::new(RefCell::new(Slot::default()));
        self.0.stores.borrow_mut().push((file, progress, slot.clone()));
        Box::pin(Answer(slot))
    }

    fn image(&self, reference: &str) -> ImageLoad {
        self.0.images.borrow_mut().push(reference.to_owned());
        ImageLoad::Denied
    }
}

fn file(name: &str) -> Incoming {
    Incoming::new(name, "image/png", Source::Bytes(Arc::from(&b"png"[..])))
}

fn hosted(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Rc<Fake> {
    let fake = Rc::new(Fake::default());
    let host = Hosted::new(Shared(fake.clone()));
    view.update(cx, |view, cx| view.set_host(Some(host), cx));
    fake
}

/// Answers the `index`th store.
fn answer(
    fake: &Fake,
    index: usize,
    result: Result<Stored, HostError>,
    cx: &mut VisualTestContext,
) {
    let slot = fake.stores.borrow()[index].2.clone();
    let waker = {
        let mut slot = slot.borrow_mut();
        slot.result = Some(result);
        slot.waker.take()
    };
    if let Some(waker) = waker {
        waker.wake();
    }
    settle(cx);
}

fn stored(reference: &str) -> Stored {
    Stored::new(reference, "cat.png", "image/png").bytes(2048).size(4, 3)
}

fn prop(
    view: &Entity<EditorView>,
    id: BlockId,
    key: &str,
    cx: &mut VisualTestContext,
) -> PropValue {
    view.read_with(cx, |view, cx| {
        let doc = view.state().read(cx).snapshot();
        doc.get(id).and_then(|block| block.props.get(key).cloned()).unwrap_or(PropValue::Null)
    })
}

fn status(
    view: &Entity<EditorView>,
    id: BlockId,
    cx: &mut VisualTestContext,
) -> Option<UploadStatus> {
    view.read_with(cx, |view, _| view.upload_status(id))
}

/// The titles the open insert menu offers.
fn menu_titles(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Vec<&'static str> {
    view.read_with(cx, |view, cx| {
        let state = view.state().read(cx);
        state.insert_menu().map(|menu| menu.entries.iter().map(|e| e.title).collect())
    })
    .unwrap_or_default()
}

/// Opens the insert menu in a new last block and chooses `title`.
fn insert(view: &Entity<EditorView>, title: &str, cx: &mut VisualTestContext) -> BlockId {
    keys(cx, "document-end enter");
    type_text(cx, "/");
    let index = menu_titles(view, cx).iter().position(|t| *t == title).expect("offered");
    let media = |view: &Entity<EditorView>, cx: &mut VisualTestContext| {
        view.read_with(cx, |view, cx| {
            let doc = view.state().read(cx).snapshot();
            let is = |id: &BlockId| {
                doc.get(*id).is_some_and(|b| b.kind.is(kinds::IMAGE) || b.kind.is(kinds::FILE))
            };
            doc.flat().into_iter().filter(is).collect::<Vec<_>>()
        })
    };
    let before = media(view, cx);
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.choose_menu_entry(Some(index), cx))
    });
    settle(cx);
    let made = media(view, cx).into_iter().find(|id| !before.contains(id));
    made.expect("an image or file block")
}

#[ui::test]
fn an_image_chosen_from_the_menu_is_kept_by_the_host_and_settled(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "alpha\n");
    let fake = hosted(&view, cx);
    fake.chosen.borrow_mut().push_back(vec![file("cat.png")]);
    let id = insert(&view, "Image", cx);
    assert_eq!(*fake.picks.borrow(), [Pick::Image]);
    assert_eq!(fake.stores.borrow().len(), 1);
    assert_eq!(fake.stores.borrow()[0].0.name, "cat.png");
    assert_eq!(status(&view, id, cx), Some(UploadStatus::Running(0.0)));

    // Progress the host reports is drawn.
    fake.stores.borrow()[0].1.set(0.5);
    settle(cx);
    assert_eq!(status(&view, id, cx), Some(UploadStatus::Running(0.5)));

    answer(&fake, 0, Ok(stored("ref-1")), cx);
    assert_eq!(status(&view, id, cx), None);
    assert_eq!(prop(&view, id, media::REFERENCE, cx), PropValue::Text("ref-1".into()));
    assert_eq!(prop(&view, id, media::NAME, cx), PropValue::Text("cat.png".into()));
    assert_eq!(prop(&view, id, media::BYTES, cx), PropValue::Int(2048));
    assert_eq!(prop(&view, id, media::WIDTH, cx), PropValue::Int(4));
    // The image is asked for once, however often it is drawn.
    settle(cx);
    assert_eq!(*fake.images.borrow(), ["ref-1"]);
    // Another host is asked again; the first one's answers are forgotten.
    let other = hosted(&view, cx);
    settle(cx);
    assert_eq!(*other.images.borrow(), ["ref-1"]);
    let first = Hosted::new(Shared(fake.clone()));
    view.update(cx, |view, cx| view.set_host(Some(first), cx));

    // The settled facts are no undo step: one undo takes back the
    // image the menu made.
    keys(cx, "secondary-z");
    let kind = view.read_with(cx, |view, cx| {
        view.state().read(cx).snapshot().get(id).map(|block| block.kind.as_str().to_owned())
    });
    assert_ne!(kind.as_deref(), Some(kinds::IMAGE));
    // Redo brings back the image with the file settled into it.
    keys(cx, "secondary-shift-z");
    assert_eq!(prop(&view, id, media::REFERENCE, cx), PropValue::Text("ref-1".into()));
    assert_eq!(fake.stores.borrow().len(), 1);
}

#[ui::test]
fn an_upload_undone_in_mid_flight_comes_back_empty(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "alpha\n");
    let fake = hosted(&view, cx);
    fake.chosen.borrow_mut().push_back(vec![file("cat.png")]);
    let id = insert(&view, "Image", cx);
    let slot = fake.stores.borrow()[0].2.clone();
    // Undo turns the block back into the paragraph it was: the upload
    // is dropped, and a late answer settles nothing into the paragraph.
    keys(cx, "secondary-z");
    assert!(slot.borrow().dropped);
    assert_eq!(status(&view, id, cx), None);
    answer(&fake, 0, Ok(stored("late")), cx);
    assert_eq!(prop(&view, id, media::REFERENCE, cx), PropValue::Null);
    keys(cx, "secondary-shift-z");
    assert_eq!(prop(&view, id, media::REFERENCE, cx), PropValue::Null, "empty, to choose again");
    assert_eq!(status(&view, id, cx), None);
}

#[ui::test]
fn a_choice_waits_and_a_second_one_for_the_block_is_ignored(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "alpha\n");
    let fake = hosted(&view, cx);
    let held = Rc::new(RefCell::new(Held::default()));
    *fake.held.borrow_mut() = Some(held.clone());
    let id = insert(&view, "Image", cx);
    assert_eq!(fake.picks.borrow().len(), 1);
    assert!(!view.update(cx, |view, cx| view.choose_for(id, Pick::Image, cx)), "one at a time");
    assert_eq!(fake.picks.borrow().len(), 1);
    let waker = {
        let mut held = held.borrow_mut();
        held.files = Some(vec![file("cat.png")]);
        held.waker.take()
    };
    waker.unwrap().wake();
    settle(cx);
    assert_eq!(fake.stores.borrow().len(), 1);
    assert!(!view.update(cx, |view, cx| view.choose_for(id, Pick::Image, cx)), "it is uploading");
}

#[ui::test]
fn a_future_that_panics_when_dropped_is_caught(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "alpha\n");
    let fake = hosted(&view, cx);
    fake.chosen.borrow_mut().push_back(vec![file("cat.png")]);
    let id = insert(&view, "Image", cx);
    fake.stores.borrow()[0].2.borrow_mut().panics_on_drop = true;
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            state.apply_edit(Some(id), |_| Some(editor_commands::Edit::new().remove_block(id)), cx)
        })
    });
    settle(cx);
    assert!(!blocks(&view, cx).contains(&id));
    let faults = view.read_with(cx, |view, _| view.faults());
    assert_eq!((faults.len(), faults[0].fault), (1, FaultKind::Host));
    type_text(cx, "!");
}

#[ui::test]
fn a_failed_upload_is_tried_again(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "alpha\n");
    let fake = hosted(&view, cx);
    fake.chosen.borrow_mut().push_back(vec![file("cat.png")]);
    let id = insert(&view, "Image", cx);
    answer(&fake, 0, Err(HostError::Failed("offline".into())), cx);
    assert_eq!(status(&view, id, cx), Some(UploadStatus::Failed));
    assert_eq!(prop(&view, id, media::REFERENCE, cx), PropValue::Null, "the block stays empty");

    assert!(view.update(cx, |view, cx| view.retry_upload(id, cx)));
    settle(cx);
    assert_eq!(fake.stores.borrow().len(), 2);
    assert_eq!(fake.stores.borrow()[1].0.name, "cat.png", "the same file again");
    answer(&fake, 1, Ok(stored("ref-2")), cx);
    assert_eq!(prop(&view, id, media::REFERENCE, cx), PropValue::Text("ref-2".into()));
    assert!(!view.update(cx, |view, cx| view.retry_upload(id, cx)), "nothing failed");

    // A reference past its limit is a failure too.
    let second = insert(&view, "Image", cx);
    view.update(cx, |view, cx| assert!(view.upload(second, file("b.png"), cx)));
    let long = "r".repeat(media::MOST_REFERENCE_BYTES + 1);
    answer(&fake, 2, Ok(stored(&long)), cx);
    assert_eq!(status(&view, second, cx), Some(UploadStatus::Failed));
}

#[ui::test]
fn a_block_removed_in_mid_upload_drops_the_hosts_work(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "alpha\n");
    let fake = hosted(&view, cx);
    fake.chosen.borrow_mut().push_back(vec![file("cat.png")]);
    let id = insert(&view, "Image", cx);
    let slot = fake.stores.borrow()[0].2.clone();
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            state.apply_edit(Some(id), |_| Some(editor_commands::Edit::new().remove_block(id)), cx)
        })
    });
    settle(cx);
    assert!(!blocks(&view, cx).contains(&id));
    assert!(slot.borrow().dropped, "the future is dropped with the block");
    assert_eq!(status(&view, id, cx), None);

    // A result that comes anyway is dropped.
    answer(&fake, 0, Ok(stored("late")), cx);
    // Undo brings back an empty block that offers to choose again.
    keys(cx, "secondary-z");
    assert!(blocks(&view, cx).contains(&id));
    assert_eq!(status(&view, id, cx), None);
    assert_eq!(prop(&view, id, media::REFERENCE, cx), PropValue::Null);
    assert_eq!(fake.stores.borrow().len(), 1, "nothing is uploaded again by itself");
}

#[ui::test]
fn several_chosen_files_fill_new_blocks_and_uploads_wait_their_turn(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "alpha\n");
    let fake = hosted(&view, cx);
    let many: Vec<Incoming> = (0..MOST_UPLOADS + 4).map(|n| file(&format!("{n}.png"))).collect();
    fake.chosen.borrow_mut().push_back(many);
    let first = insert(&view, "File", cx);
    assert_eq!(*fake.picks.borrow(), [Pick::File]);
    let all = blocks(&view, cx);
    let files: Vec<BlockId> =
        all.iter().copied().skip_while(|id| *id != first).take(MOST_UPLOADS + 4).collect();
    assert_eq!(files.len(), MOST_UPLOADS + 4);
    let last = *files.last().unwrap();
    assert_eq!(fake.stores.borrow().len(), MOST_UPLOADS);
    assert_eq!(status(&view, last, cx), Some(UploadStatus::Waiting));
    answer(&fake, 0, Ok(Stored::new("f-0", "0.png", "image/png")), cx);
    assert_eq!(prop(&view, first, media::REFERENCE, cx), PropValue::Text("f-0".into()));
    assert_eq!(fake.stores.borrow().len(), MOST_UPLOADS + 1, "a waiting one starts");
    // Removing three running ones at once starts the three still waiting.
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            let edit = files[1..4]
                .iter()
                .fold(editor_commands::Edit::new(), |edit, id| edit.remove_block(*id));
            state.apply_edit(None, |_| Some(edit), cx)
        })
    });
    settle(cx);
    assert_eq!(fake.stores.borrow().len(), MOST_UPLOADS + 4);
    let running = files[4..]
        .iter()
        .filter(|id| matches!(status(&view, **id, cx), Some(UploadStatus::Running(_))))
        .count();
    assert_eq!(running, MOST_UPLOADS);
    assert_eq!(status(&view, last, cx), Some(UploadStatus::Running(0.0)));
    let kinds_made = view.read_with(cx, |view, cx| {
        let doc = view.state().read(cx).snapshot();
        files.iter().filter_map(|id| doc.get(*id)).all(|block| block.kind.is(kinds::FILE))
    });
    assert!(kinds_made);
}

#[ui::test]
fn a_host_that_panics_fails_the_upload_and_is_reported(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "alpha\n");
    let fake = hosted(&view, cx);
    fake.chosen.borrow_mut().push_back(vec![file("cat.png")]);
    fake.store_panics.set(true);
    let id = insert(&view, "Image", cx);
    assert_eq!(status(&view, id, cx), Some(UploadStatus::Failed));
    let faults = view.read_with(cx, |view, _| view.faults());
    assert_eq!(faults.len(), 1);
    assert_eq!(
        (faults[0].kind.as_str(), faults[0].fault, faults[0].count),
        ("", FaultKind::Host, 1)
    );

    // A future that panics when polled fails the same way.
    fake.store_panics.set(false);
    assert!(view.update(cx, |view, cx| view.retry_upload(id, cx)));
    settle(cx);
    let slot = fake.stores.borrow()[0].2.clone();
    let waker = {
        let mut slot = slot.borrow_mut();
        slot.panics = true;
        slot.waker.take()
    };
    waker.unwrap().wake();
    settle(cx);
    assert_eq!(status(&view, id, cx), Some(UploadStatus::Failed));
    let faults = view.read_with(cx, |view, _| view.faults());
    assert_eq!(faults[0].count, 2);
    type_text(cx, "!");
}

#[ui::test]
fn without_a_host_nothing_is_offered_or_uploaded(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "alpha\n");
    // An image block another replica filled is drawn with no host.
    let props =
        editor_model::Props::from([(media::REFERENCE.to_owned(), PropValue::Text("ref-9".into()))]);
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            state.apply_edit(
                None,
                |edit| {
                    let id = edit.new_id();
                    Some(editor_commands::Edit::new().insert_block(
                        None,
                        1,
                        id,
                        kinds::IMAGE,
                        props,
                        "",
                    ))
                },
                cx,
            )
        })
    });
    settle(cx);
    keys(cx, "document-start end enter");
    type_text(cx, "/");
    let titles = menu_titles(&view, cx);
    assert!(!titles.is_empty());
    assert!(!titles.contains(&"Image") && !titles.contains(&"File"));
    let image = view.read_with(cx, |view, cx| {
        let doc = view.state().read(cx).snapshot();
        doc.flat().into_iter().find(|id| doc.get(*id).unwrap().kind.is(kinds::IMAGE))
    });
    let image = image.expect("the image block was read");
    view.update(cx, |view, cx| assert!(!view.upload(image, file("x.png"), cx)));
    assert_eq!(status(&view, image, cx), None);

    // Given a host, the rows are offered.
    let _fake = hosted(&view, cx);
    keys(cx, "escape backspace");
    type_text(cx, "/");
    assert!(menu_titles(&view, cx).contains(&"Image"));
}
