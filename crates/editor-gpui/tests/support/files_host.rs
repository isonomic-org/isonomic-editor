// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A fake host that keeps files, and the clipboard and drop helpers,
//! for the tests of images and files that come in.
#![allow(dead_code)]

use std::cell::RefCell;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use super::common::{keys, settle};
use editor_blocks::media;
use editor_gpui::EditorView;
use editor_gpui::host::{Host, HostError, HostFuture, Hosted, Incoming, Progress, Source, Stored};
use editor_model::{BlockId, PropValue};
use ui::{
    App, ClipboardEntry, ClipboardItem, Entity, ExternalPaths, Image, ImageFormat, Pixels, Point,
    VisualTestContext, point, px,
};

/// The answer to one `store`, given by the test when it likes.
#[derive(Default)]
pub struct Slot {
    result: Option<Result<Stored, HostError>>,
    waker: Option<Waker>,
    pub dropped: bool,
}

pub struct Answer(Rc<RefCell<Slot>>);

impl Drop for Answer {
    fn drop(&mut self) {
        if let Ok(mut slot) = self.0.try_borrow_mut() {
            slot.dropped = true;
        }
    }
}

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
pub struct Fake {
    pub stores: RefCell<Vec<(Incoming, Rc<RefCell<Slot>>)>>,
}

impl Fake {
    pub fn files(&self) -> Vec<(String, String, Source)> {
        let stores = self.stores.borrow();
        stores.iter().map(|(f, _)| (f.name.clone(), f.mime.clone(), f.source.clone())).collect()
    }

    pub fn give(&self, index: usize, reference: &str, cx: &mut VisualTestContext) {
        let file = self.stores.borrow()[index].0.clone();
        self.answer(index, Ok(Stored::new(reference, file.name, file.mime).bytes(3)), cx);
    }

    /// Store call `index` fails.
    pub fn fail(&self, index: usize, cx: &mut VisualTestContext) {
        self.answer(index, Err(HostError::Failed("full".to_owned())), cx);
    }

    /// Whether store call `index`'s work was dropped.
    pub fn dropped(&self, index: usize) -> bool {
        self.stores.borrow()[index].1.borrow().dropped
    }

    fn answer(&self, index: usize, result: Result<Stored, HostError>, cx: &mut VisualTestContext) {
        let slot = self.stores.borrow()[index].1.clone();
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
}

pub struct Shared(pub Rc<Fake>);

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

pub fn hosted(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Rc<Fake> {
    let fake = Rc::new(Fake::default());
    view.update(cx, |view, cx| view.set_host(Some(Hosted::new(Shared(fake.clone()))), cx));
    settle(cx);
    fake
}

pub fn png(bytes: Vec<u8>) -> ClipboardEntry {
    ClipboardEntry::Image(Image::from_bytes(ImageFormat::Png, bytes))
}

pub fn paths(names: &[&str]) -> ExternalPaths {
    ExternalPaths(names.iter().map(|name| PathBuf::from(format!("/in/{name}"))).collect())
}

pub fn paste(entries: Vec<ClipboardEntry>, cx: &mut VisualTestContext) {
    cx.write_to_clipboard(ClipboardItem { entries });
    keys(cx, "secondary-v");
}

/// Each block's type, and its reference when it has one.
pub fn shape(
    view: &Entity<EditorView>,
    cx: &mut VisualTestContext,
) -> Vec<(String, Option<String>)> {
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

pub fn kinds_of(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Vec<String> {
    shape(view, cx).into_iter().map(|(kind, _)| kind).collect()
}

/// A point in the top half of `block`'s row.
pub fn over(
    view: &Entity<EditorView>,
    block: BlockId,
    cx: &mut VisualTestContext,
) -> Point<Pixels> {
    let bounds = view.read_with(cx, |view, _| view.row_bounds(block)).unwrap();
    point(bounds.center().x, bounds.origin.y + px(2.))
}
