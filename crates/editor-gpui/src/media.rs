// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Images and files in and out through the host (B29). A block is made
//! empty, as one undo step; the host keeps the file, and its reference
//! and facts are settled into the block with no undo step of their own.
//! What is under way is this view's, never the document's: another
//! replica sees an empty block until the facts arrive.

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::future::poll_fn;
use std::rc::{Rc, Weak};
use std::task::Poll;

use editor_blocks::{bookmark, media};
use editor_commands::Edit;
use editor_model::{BlockId, Props, kinds};
use ui::base::input::{InputEvent, InputState};
use ui::{App, AppContext as _, Context, Entity, ImageSource, Subscription, Task, WeakEntity};

use crate::host::{HostError, HostFuture, Hosted, ImageLoad, Incoming, Pick, Progress, Stored};
use crate::state::{EditorEvent, EditorState};
use crate::view::EditorView;

/// What an empty bookmark's field says.
pub const ADDRESS_HINT: &str = "Paste or type a link";

/// How many uploads of one editor run at once (B27); the others wait.
pub const MOST_UPLOADS: usize = 16;

/// Where an upload into a block is.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum UploadStatus {
    /// Waiting for one of the others to end.
    Waiting,
    /// The host is keeping it; how far it has come, from 0 to 1.
    Running(f32),
    /// The host failed or refused; it can be tried again.
    Failed,
}

struct Upload {
    file: Incoming,
    progress: Progress,
    failed: bool,
    /// The work while it runs. Dropping it drops the host's future.
    task: Option<Task<()>>,
}

/// An image as the host answered for its reference.
pub(crate) enum Shown {
    Ready(ImageSource),
    Pending(#[allow(dead_code)] Task<()>),
    Denied,
}

/// One view's uploads and the images it was given, kept while it lives.
#[derive(Default)]
pub(crate) struct Media {
    uploads: HashMap<BlockId, Upload>,
    waiting: VecDeque<BlockId>,
    images: HashMap<String, Shown>,
    /// The mention search under way; a newer one replaces it.
    pub(crate) search: Option<Task<()>>,
    /// Bookmark blocks whose preview was asked for, with the work.
    pub(crate) previews: HashMap<BlockId, Option<Task<()>>>,
    /// The address fields of empty bookmark blocks.
    fields: HashMap<BlockId, (Entity<InputState>, Subscription)>,
}

impl Media {
    /// Drops every upload, as when another document is shown.
    pub fn clear(&mut self) {
        self.uploads.clear();
        self.waiting.clear();
        self.search = None;
        self.previews.clear();
        self.fields.clear();
    }

    pub fn status(&self, block: BlockId) -> Option<UploadStatus> {
        let upload = self.uploads.get(&block)?;
        Some(match (upload.failed, &upload.task) {
            (true, _) => UploadStatus::Failed,
            (false, Some(_)) => UploadStatus::Running(upload.progress.get()),
            (false, None) => UploadStatus::Waiting,
        })
    }

    pub fn file_name(&self, block: BlockId) -> Option<&str> {
        self.uploads.get(&block).map(|upload| upload.file.name.as_str())
    }

    fn running(&self) -> usize {
        self.uploads.values().filter(|upload| upload.task.is_some()).count()
    }

    /// Drops the uploads into blocks `keep` says are gone, which drops
    /// the host's futures for them.
    fn prune(&mut self, keep: impl Fn(BlockId) -> bool) -> bool {
        let before = self.uploads.len();
        self.uploads.retain(|id, _| keep(*id));
        self.waiting.retain(|id| keep(*id));
        self.previews.retain(|id, _| keep(*id));
        self.fields.retain(|id, _| keep(*id));
        before != self.uploads.len()
    }

    /// The field where the address of empty bookmark `block` is typed,
    /// made on first use. Enter sets the address, when it is a web
    /// address, as one undo step.
    pub fn address_field(
        this: &Rc<RefCell<Self>>,
        block: BlockId,
        state: &Entity<EditorState>,
        window: &mut ui::Window,
        cx: &mut App,
    ) -> Entity<InputState> {
        if let Some((field, _)) = this.borrow().fields.get(&block) {
            return field.clone();
        }
        let field = cx.new(|cx| InputState::new(window, cx).placeholder(ADDRESS_HINT));
        let state = state.downgrade();
        let entered = cx.subscribe(&field, move |field, event: &InputEvent, cx| {
            let InputEvent::PressEnter { .. } = event else { return };
            let typed = field.read(cx).value().to_string();
            let Some(url) = crate::openable(&typed) else { return };
            let _ = state.update(cx, |state, cx| {
                let edit = Edit::new().set_prop(block, bookmark::URL, url.as_str());
                state.apply_edit(Some(block), |_| Some(edit), cx)
            });
        });
        this.borrow_mut().fields.insert(block, (field.clone(), entered));
        field
    }

    /// Asks `host` once what `url` points at, for bookmark `block`, and
    /// settles the answer, held to its limits, into the block.
    pub fn preview(
        this: &Rc<RefCell<Self>>,
        host: &Hosted,
        block: BlockId,
        url: &str,
        state: &Entity<EditorState>,
        cx: &mut App,
    ) {
        if this.borrow().previews.contains_key(&block) {
            return;
        }
        let future = host.preview_link(url);
        let state = state.downgrade();
        let task = cx.spawn(async move |cx| {
            let Some(preview) = future.await else { return };
            let _ = state.update(cx, |state, cx| {
                state.settle_edit(block, |_| Some(preview_edit(block, &preview)), cx)
            });
        });
        this.borrow_mut().previews.insert(block, Some(task));
    }

    /// The image `reference` names, asking `host` the first time. A
    /// pending answer is awaited, then `view` is drawn again.
    pub fn image(
        this: &Rc<RefCell<Self>>,
        host: &Hosted,
        reference: &str,
        view: WeakEntity<EditorView>,
        cx: &mut App,
    ) -> Option<ImageSource> {
        if let Some(shown) = this.borrow().images.get(reference) {
            return match shown {
                Shown::Ready(source) => Some(source.clone()),
                _ => None,
            };
        }
        let shown = match host.image(reference) {
            ImageLoad::Ready(source) => Shown::Ready(source),
            ImageLoad::Pending(future) => Shown::Pending(await_image(
                Rc::downgrade(this),
                reference.to_owned(),
                future,
                view,
                cx,
            )),
            _ => Shown::Denied,
        };
        let source = match &shown {
            Shown::Ready(source) => Some(source.clone()),
            _ => None,
        };
        this.borrow_mut().images.insert(reference.to_owned(), shown);
        source
    }
}

fn await_image(
    media: Weak<RefCell<Media>>,
    reference: String,
    future: HostFuture<Option<ImageSource>>,
    view: WeakEntity<EditorView>,
    cx: &mut App,
) -> Task<()> {
    cx.spawn(async move |cx| {
        let source = future.await;
        let Some(media) = media.upgrade() else { return };
        let shown = source.map_or(Shown::Denied, Shown::Ready);
        media.borrow_mut().images.insert(reference, shown);
        let _ = view.update(cx, |_, cx| cx.notify());
    })
}

/// What an upload's work gives next: a change of its progress, or the
/// host's answer.
enum Step {
    Moved,
    Done(Result<Stored, HostError>),
}

impl EditorView {
    /// Where the upload into `block` is; `None` when none is under way
    /// or failed.
    pub fn upload_status(&self, block: BlockId) -> Option<UploadStatus> {
        self.custom.media.borrow().status(block)
    }

    /// Asks the host to keep `file` for the empty image or file block
    /// `block`. `false` with no host, or when the block is not an empty
    /// image or file block.
    pub fn upload(&mut self, block: BlockId, file: Incoming, cx: &mut Context<Self>) -> bool {
        let empty = {
            let doc = self.state.read(cx).snapshot();
            doc.get(block).is_some_and(|b| is_media(&b.kind) && reference(&b.props).is_none())
        };
        if !empty || self.custom.host.is_none() {
            return false;
        }
        let upload = Upload { file, progress: Progress::default(), failed: false, task: None };
        self.custom.media.borrow_mut().uploads.insert(block, upload);
        self.start_or_queue(block, cx);
        true
    }

    /// Tries a failed upload again. `false` when none failed there.
    pub fn retry_upload(&mut self, block: BlockId, cx: &mut Context<Self>) -> bool {
        let failed = {
            let mut media = self.custom.media.borrow_mut();
            let upload = media.uploads.get_mut(&block).filter(|upload| upload.failed);
            upload.map(|upload| {
                upload.failed = false;
                upload.progress = Progress::default();
            })
        };
        if failed.is_none() {
            return false;
        }
        self.start_or_queue(block, cx);
        true
    }

    /// Asks the host for images or files to fill the empty block
    /// `block`: the first goes in it, the others into new blocks after
    /// it, as one more undo step.
    pub fn choose_for(&mut self, block: BlockId, what: Pick, cx: &mut Context<Self>) -> bool {
        let Some(host) = self.custom.host.clone() else { return false };
        let chosen = host.pick(what, cx);
        cx.spawn(async move |this, cx| {
            let files = chosen.await;
            let _ = this.update(cx, |this, cx| this.chosen(block, files, cx));
        })
        .detach();
        true
    }

    fn chosen(&mut self, block: BlockId, files: Vec<Incoming>, cx: &mut Context<Self>) {
        let mut files = files.into_iter();
        let Some(first) = files.next() else { return };
        let kind = self.state.read(cx).snapshot().get(block).map(|b| b.kind.clone());
        let Some(kind) = kind.filter(is_media) else { return };
        let rest: Vec<Incoming> = files.collect();
        let mut made = Vec::new();
        if !rest.is_empty() {
            self.state.update(cx, |state, cx| {
                state.apply_edit(
                    Some(block),
                    |edit| {
                        let doc = edit.document();
                        let (parent, at) = (doc.parent(block), doc.index_in_parent(block)?);
                        let mut out = Edit::new();
                        for offset in 0..rest.len() {
                            let id = edit.new_id();
                            made.push(id);
                            out = out.insert_block(
                                parent,
                                at + 1 + offset,
                                id,
                                kind.as_str(),
                                Props::new(),
                                "",
                            );
                        }
                        Some(out)
                    },
                    cx,
                )
            });
        }
        self.upload(block, first, cx);
        for (id, file) in made.into_iter().zip(rest) {
            self.upload(id, file, cx);
        }
    }

    /// Starts the upload into `block`, or queues it behind the others.
    fn start_or_queue(&mut self, block: BlockId, cx: &mut Context<Self>) {
        let Some(host) = self.custom.host.clone() else { return };
        let (file, progress) = {
            let mut media = self.custom.media.borrow_mut();
            if media.running() >= MOST_UPLOADS {
                if !media.waiting.contains(&block) {
                    media.waiting.push_back(block);
                }
                cx.notify();
                return;
            }
            let Some(upload) = media.uploads.get(&block) else { return };
            (upload.file.clone(), upload.progress.clone())
        };
        let future = host.store(file, progress.clone(), cx);
        let task = cx.spawn(async move |this, cx| {
            let mut future = future;
            let mut seen = progress.get();
            loop {
                let step = poll_fn(|task| {
                    progress.wake_on_change(task.waker());
                    if progress.get() != seen {
                        return Poll::Ready(Step::Moved);
                    }
                    future.as_mut().poll(task).map(Step::Done)
                })
                .await;
                match step {
                    Step::Moved => {
                        seen = progress.get();
                        let _ = this.update(cx, |_, cx| cx.notify());
                    }
                    Step::Done(result) => {
                        let _ = this.update(cx, |this, cx| this.finish(block, result, cx));
                        return;
                    }
                }
            }
        });
        if let Some(upload) = self.custom.media.borrow_mut().uploads.get_mut(&block) {
            upload.task = Some(task);
        }
        cx.notify();
    }

    /// Settles what the host kept into `block`, or marks the upload
    /// failed; then starts the next waiting one. A result for a block
    /// that is gone is dropped.
    fn finish(
        &mut self,
        block: BlockId,
        result: Result<Stored, HostError>,
        cx: &mut Context<Self>,
    ) {
        if !self.custom.media.borrow().uploads.contains_key(&block) {
            return;
        }
        let settled = result.ok().filter(fits).is_some_and(|stored| {
            self.state.update(cx, |state, cx| {
                state.settle_edit(block, |_| Some(facts(block, &stored)), cx)
            })
        });
        {
            let mut media = self.custom.media.borrow_mut();
            if settled {
                media.uploads.remove(&block);
            } else if let Some(upload) = media.uploads.get_mut(&block) {
                upload.failed = true;
                upload.task = None;
            }
        }
        let next = self.custom.media.borrow_mut().waiting.pop_front();
        if let Some(next) = next {
            self.start_or_queue(next, cx);
        }
        cx.notify();
    }

    /// Drops the uploads into blocks that left the document.
    pub(crate) fn prune_uploads(&mut self, cx: &mut Context<Self>) {
        let doc = self.state.read(cx).snapshot();
        let gone = self.custom.media.borrow_mut().prune(|id| doc.contains(id));
        if gone {
            let next = self.custom.media.borrow_mut().waiting.pop_front();
            if let Some(next) = next {
                self.start_or_queue(next, cx);
            }
        }
    }

    /// What the view does when its state tells it something.
    pub(crate) fn heard(&mut self, event: &EditorEvent, cx: &mut Context<Self>) {
        match event {
            EditorEvent::Edited | EditorEvent::Merged => self.prune_uploads(cx),
            EditorEvent::Choose { block, what } => {
                self.choose_for(*block, *what, cx);
            }
            EditorEvent::MentionQuery { query, asked } => self.search_mentions(query, *asked, cx),
            _ => {}
        }
    }
}

pub(crate) fn is_media(kind: &editor_model::BlockKind) -> bool {
    kind.is(kinds::IMAGE) || kind.is(kinds::FILE)
}

/// The block's reference, when it has one.
pub(crate) fn reference(props: &Props) -> Option<&str> {
    props.get(media::REFERENCE).and_then(|value| value.as_text()).filter(|r| !r.is_empty())
}

/// Whether what the host kept may go into a block: a reference that is
/// there and within its limit (B27).
fn fits(stored: &Stored) -> bool {
    !stored.reference.is_empty() && stored.reference.len() <= media::MOST_REFERENCE_BYTES
}

/// The edit that writes what the host kept into `block`.
fn facts(block: BlockId, stored: &Stored) -> Edit {
    let count = |value: u64| i64::try_from(value).unwrap_or(i64::MAX);
    let mut edit = Edit::new()
        .set_prop(block, media::REFERENCE, stored.reference.as_str())
        .set_prop(block, media::NAME, stored.name.as_str())
        .set_prop(block, media::MIME, stored.mime.as_str())
        .set_prop(block, media::BYTES, count(stored.bytes));
    if let (Some(width), Some(height)) = (stored.width, stored.height) {
        edit = edit.set_prop(block, media::WIDTH, i64::from(width)).set_prop(
            block,
            media::HEIGHT,
            i64::from(height),
        );
    }
    edit
}

/// The edit that writes a link's preview into bookmark `block`.
fn preview_edit(block: BlockId, preview: &crate::host::LinkPreview) -> Edit {
    use editor_commands::cut_to;
    let fields = [
        (bookmark::TITLE, &preview.title, bookmark::MOST_TITLE_BYTES),
        (bookmark::DESCRIPTION, &preview.description, bookmark::MOST_DESCRIPTION_BYTES),
        (bookmark::SITE, &preview.site, bookmark::MOST_TITLE_BYTES),
    ];
    let mut edit = Edit::new();
    for (key, value, most) in fields {
        if let Some(value) = value.as_deref().filter(|v| !v.is_empty()) {
            edit = edit.set_prop(block, key, cut_to(value, most).as_str());
        }
    }
    let image = preview.image.as_deref().filter(|r| r.len() <= media::MOST_REFERENCE_BYTES);
    if let Some(image) = image.filter(|r| !r.is_empty()) {
        edit = edit.set_prop(block, bookmark::IMAGE, image);
    }
    edit
}

/// A stored file as a block holds it, for [`crate::host::Host::open_file`].
pub(crate) fn stored_of(props: &Props) -> Option<Stored> {
    let text = |key: &str| props.get(key).and_then(|value| value.as_text()).unwrap_or_default();
    let count = |key: &str| props.get(key).and_then(|value| value.as_int()).unwrap_or(0);
    let stored = Stored::new(reference(props)?, text(media::NAME), text(media::MIME));
    Some(stored.bytes(u64::try_from(count(media::BYTES)).unwrap_or(0)))
}
