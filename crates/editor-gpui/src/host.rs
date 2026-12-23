// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The host (B29): what an editor asks the app for when it needs the
//! outside. The editor never opens an address, reads a path or fetches
//! anything itself; every method has a default that denies, so an app
//! writes only what it has to offer. Links, images, files, mentions
//! and link previews go through it.

use std::cell::RefCell;
use std::fmt;
use std::future::Future;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::pin::Pin;
use std::rc::{Rc, Weak};
use std::task::Poll;

use editor_model::{ActionButton, BlockId, Embed, PropValue};
use ui::{App, AsyncApp, Entity, WeakEntity};

use crate::guard::Guard;
pub use crate::host_types::{
    HostError, ImageLoad, Incoming, LinkPreview, MentionHit, NewShared, Pick, Progress, SharedDoc,
    Source, Stored, TemplateHit,
};
use crate::state::{EditorEvent, EditorState};
use crate::view::EditorView;

/// Work a host does for a call, polled by the editor on the main
/// thread. Dropping it cancels the work.
pub type HostFuture<T> = Pin<Box<dyn Future<Output = T> + 'static>>;

/// A future that is ready at once with a denial.
pub fn deny<T: 'static>() -> HostFuture<Result<T, HostError>> {
    Box::pin(std::future::ready(Err(HostError::Denied)))
}

/// A future that is ready at once with nothing.
pub fn none<T: Default + 'static>() -> HostFuture<T> {
    Box::pin(std::future::ready(T::default()))
}

/// What an app offers the editor. Calls come on the main thread and
/// return at once; those that act at once get the app context. A call
/// that panics, or a future that panics when polled, counts as a
/// denial: the editor catches it, records a fault and goes on.
pub trait Host: 'static {
    /// The image a reference names. Asked once per reference while the
    /// editor lives, while the image is drawn.
    fn image(&self, _reference: &str) -> ImageLoad {
        ImageLoad::Denied
    }

    /// Keeps a file or image that came in, for a reference to it, and
    /// tells how far it has come through `progress`.
    fn store(
        &self,
        _file: Incoming,
        _progress: Progress,
        _cx: &mut App,
    ) -> HostFuture<Result<Stored, HostError>> {
        deny()
    }

    /// Lets the person choose images or files.
    fn pick(&self, _what: Pick, _cx: &mut App) -> HostFuture<Vec<Incoming>> {
        none()
    }

    /// Opens a stored file, for a click on a file block. `true` when
    /// the host opened it.
    fn open_file(&self, _file: &Stored, _cx: &mut App) -> bool {
        false
    }

    /// Opens an address a person clicked, which has passed the
    /// editor's list of schemes (`https`, `http`, `mailto`). `true`
    /// when the host opened it. Links to blocks of the document never
    /// come here; the editor follows them itself.
    fn open_link(&self, _url: &str, _cx: &mut App) -> bool {
        false
    }

    /// What an address points at, for a bookmark.
    fn preview_link(&self, _url: &str) -> HostFuture<Option<LinkPreview>> {
        none()
    }

    /// The mentions of `kind` that match `query`.
    fn search_mentions(&self, _kind: &str, _query: &str) -> HostFuture<Vec<MentionHit>> {
        none()
    }

    /// The current label of one mention, to draw in place of the saved
    /// label. Asked once per kind and ID while the editor lives, when a
    /// mention is in a row being drawn. The label is drawn, cut to the
    /// limit of a saved label, and never written into the document;
    /// `None`, an empty label or a panic keeps the saved label.
    fn mention(&self, _kind: &str, _id: &str) -> HostFuture<Option<MentionHit>> {
        none()
    }

    /// Lets the person choose what an embed of `engine` shows (B50): the
    /// reference, and the title and fallback text that stand for it. Its
    /// engine is the block's, whatever the answer says.
    fn pick_embed(&self, _engine: &str, _cx: &mut App) -> HostFuture<Option<Embed>> {
        none()
    }

    /// Opens what an embed shows in the app itself, for one the editor
    /// has no view for. `true` when the host opened it.
    fn open_embed(&self, _embed: &Embed, _cx: &mut App) -> bool {
        false
    }

    /// Does action `name` for button `block`, pressed by the person
    /// (B52), when it is no command of the app's; the editor may be
    /// read-only. `args` come from the document, which others may have
    /// written: they are checked here as any input is. `true` when the
    /// host knows the action.
    fn action(&self, _name: &str, _args: &PropValue, _block: BlockId, _cx: &mut App) -> bool {
        false
    }

    /// Lets the person choose what a new button says and does.
    fn pick_button(&self, _cx: &mut App) -> HostFuture<Option<ActionButton>> {
        none()
    }

    /// The templates the insert menu lists (B51), best first; asked once
    /// each time the menu opens, which then finds in their titles what
    /// is typed. At most [`crate::MOST_TEMPLATES`] are shown.
    fn templates(&self, _cx: &mut App) -> HostFuture<Vec<TemplateHit>> {
        none()
    }

    /// The blocks of template `id`, as the editor's `fragment` wrote them.
    fn template(&self, _id: &str, _cx: &mut App) -> HostFuture<Option<Vec<u8>>> {
        none()
    }

    /// The shared document `id` that a synced block shows (B53): what it
    /// was saved as, and a replica number for this editor. Asked once
    /// while the editor lives, when a block with it is first drawn, and
    /// again when the person asks to try again. `None` when there is
    /// none, or this person may not see it.
    fn shared_open(&self, _id: &str, _cx: &mut App) -> HostFuture<Option<SharedDoc>> {
        none()
    }

    /// Whether the app keeps shared documents, so that people can make
    /// synced blocks. Asked when the host is given to the editor.
    fn keeps_shared(&self) -> bool {
        false
    }

    /// Makes room for a new shared document. The editor fills it and
    /// tells the app to save it with a change of its own
    /// (`SharedEdited`); one that no page refers to in the end is the
    /// app's to drop.
    fn shared_create(&self, _cx: &mut App) -> HostFuture<Option<NewShared>> {
        none()
    }

    /// Opens what a mention names. `true` when the host opened it.
    fn open_mention(&self, _kind: &str, _id: &str, _cx: &mut App) -> bool {
        false
    }
}

/// The editor's handle on an app's host, as a block's view gets it from
/// `BlockCx::host`: the calls a block may make, each behind the guard.
/// A panic in a call, or in polling or dropping its future, counts as a
/// denial and is recorded as this editor's fault. Opaque; cheap to
/// clone.
#[derive(Clone)]
pub struct Hosted {
    host: Rc<dyn Host>,
    editor: Option<Editor>,
    /// The app's own mention kinds, with their group titles.
    kinds: Rc<Vec<(String, String)>>,
}

/// The editor a host's calls are made for, which records their faults.
#[derive(Clone)]
struct Editor {
    guard: Weak<RefCell<Guard>>,
    view: WeakEntity<EditorView>,
    cx: AsyncApp,
}

/// A host's future behind the guard: polling it and dropping it are
/// both caught, and a panic in either is recorded as a fault.
struct Guarded<T> {
    future: Option<HostFuture<T>>,
    fallback: fn() -> T,
    host: Hosted,
}

impl<T> Guarded<T> {
    /// Lets the future go, catching a panic in its drop.
    fn let_go(&mut self) -> bool {
        let dropped = self.future.take();
        catch_unwind(AssertUnwindSafe(move || drop(dropped))).is_ok()
    }
}

impl<T> Future for Guarded<T> {
    type Output = T;

    fn poll(mut self: Pin<&mut Self>, task: &mut std::task::Context<'_>) -> Poll<T> {
        let Some(running) = self.future.as_mut() else { return Poll::Ready((self.fallback)()) };
        match catch_unwind(AssertUnwindSafe(|| running.as_mut().poll(task))) {
            Ok(Poll::Ready(value)) => {
                // Done: dropped here, where a panic is still caught.
                if !self.let_go() {
                    self.host.fault();
                }
                Poll::Ready(value)
            }
            Ok(Poll::Pending) => Poll::Pending,
            Err(_) => {
                self.let_go();
                self.host.fault();
                Poll::Ready((self.fallback)())
            }
        }
    }
}

impl<T> Drop for Guarded<T> {
    fn drop(&mut self) {
        if self.future.is_some() && !self.let_go() {
            self.host.fault();
        }
    }
}

impl fmt::Debug for Hosted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Hosted")
    }
}

#[doc(hidden)]
impl Hosted {
    pub fn new(host: impl Host) -> Self {
        Self { host: Rc::new(host), editor: None, kinds: Rc::default() }
    }

    #[doc(hidden)]
    /// The same host, asked for mentions of `kinds` (name, group title)
    /// besides the standard ones.
    pub fn with_mention_kinds(mut self, kinds: Vec<(String, String)>) -> Self {
        self.kinds = Rc::new(kinds);
        self
    }

    #[doc(hidden)]
    pub fn mention_kinds(&self) -> &[(String, String)] {
        &self.kinds
    }

    #[doc(hidden)]
    /// Whether two are the same host, made once and cloned.
    pub fn same(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.host, &other.host)
    }

    /// The same host, its faults recorded by `guard` and sent by
    /// `view`'s editor.
    pub(crate) fn attach(
        &self,
        guard: &Rc<RefCell<Guard>>,
        view: WeakEntity<EditorView>,
        cx: &App,
    ) -> Self {
        let editor = Editor { guard: Rc::downgrade(guard), view, cx: cx.to_async() };
        Self { host: self.host.clone(), editor: Some(editor), kinds: self.kinds.clone() }
    }

    /// Runs a call; `None` when it panicked.
    fn call<T>(&self, call: impl FnOnce(&dyn Host) -> T) -> Option<T> {
        let made = catch_unwind(AssertUnwindSafe(|| call(&*self.host)));
        if made.is_err() {
            self.fault();
        }
        made.ok()
    }

    /// Records that the host panicked, and tells the editor's
    /// subscribers after the call.
    fn fault(&self) {
        let Some(editor) = &self.editor else { return };
        let Some(guard) = editor.guard.upgrade() else { return };
        guard.borrow_mut().host_panicked();
        let view = editor.view.clone();
        editor
            .cx
            .spawn(async move |cx| {
                cx.update(|cx| {
                    let Some(view) = view.upgrade() else { return };
                    let state = view.read(cx).state().clone();
                    let fresh = guard.borrow_mut().take_fresh();
                    state.update(cx, |_, cx| {
                        for fault in fresh {
                            cx.emit(EditorEvent::Faulted(fault));
                        }
                    });
                })
            })
            .detach();
    }

    /// `future`, giving `fallback` when it panics when polled. A panic
    /// while it is dropped, as when its block is removed, is caught too.
    fn guard<T: 'static>(&self, future: HostFuture<T>, fallback: fn() -> T) -> HostFuture<T> {
        Box::pin(Guarded { future: Some(future), fallback, host: self.clone() })
    }

    /// [`Host::open_link`]; `false` when it panics.
    pub fn open_link(&self, url: &str, cx: &mut App) -> bool {
        self.call(|host| host.open_link(url, cx)).unwrap_or(false)
    }

    /// [`Host::open_file`]; `false` when it panics.
    pub fn open_file(&self, file: &Stored, cx: &mut App) -> bool {
        self.call(|host| host.open_file(file, cx)).unwrap_or(false)
    }

    /// [`Host::open_mention`]; `false` when it panics.
    pub fn open_mention(&self, kind: &str, id: &str, cx: &mut App) -> bool {
        self.call(|host| host.open_mention(kind, id, cx)).unwrap_or(false)
    }

    /// [`Host::pick`]; nothing when it panics.
    pub fn pick(&self, what: Pick, cx: &mut App) -> HostFuture<Vec<Incoming>> {
        let future = self.call(|host| host.pick(what, cx)).unwrap_or_else(none);
        self.guard(future, Vec::new)
    }

    /// [`Host::store`]; [`HostError::Failed`] when it panics.
    pub fn store(
        &self,
        file: Incoming,
        progress: Progress,
        cx: &mut App,
    ) -> HostFuture<Result<Stored, HostError>> {
        let panicked = || Err(HostError::Failed("the host failed".to_owned()));
        let future = self.call(|host| host.store(file, progress, cx));
        self.guard(future.unwrap_or_else(|| Box::pin(std::future::ready(panicked()))), panicked)
    }

    #[doc(hidden)]
    /// [`Host::search_mentions`]; nothing when it panics.
    pub fn search_mentions(&self, kind: &str, query: &str) -> HostFuture<Vec<MentionHit>> {
        let future = self.call(|host| host.search_mentions(kind, query)).unwrap_or_else(none);
        self.guard(future, Vec::new)
    }

    #[doc(hidden)]
    /// [`Host::mention`]; nothing when it panics.
    pub fn mention(&self, kind: &str, id: &str) -> HostFuture<Option<MentionHit>> {
        let future = self.call(|host| host.mention(kind, id)).unwrap_or_else(none);
        self.guard(future, || None)
    }

    #[doc(hidden)]
    /// [`Host::preview_link`]; nothing when it panics.
    pub fn preview_link(&self, url: &str) -> HostFuture<Option<LinkPreview>> {
        let future = self.call(|host| host.preview_link(url)).unwrap_or_else(none);
        self.guard(future, || None)
    }

    /// [`Host::pick_embed`]; nothing when it panics.
    pub(crate) fn pick_embed(&self, engine: &str, cx: &mut App) -> HostFuture<Option<Embed>> {
        let future = self.call(|host| host.pick_embed(engine, cx)).unwrap_or_else(none);
        self.guard(future, || None)
    }

    /// [`Host::action`]; `false` when it panics.
    pub(crate) fn action(
        &self,
        name: &str,
        args: &PropValue,
        block: BlockId,
        cx: &mut App,
    ) -> bool {
        self.call(|host| host.action(name, args, block, cx)).unwrap_or(false)
    }

    /// [`Host::pick_button`]; nothing when it panics.
    pub(crate) fn pick_button(&self, cx: &mut App) -> HostFuture<Option<ActionButton>> {
        let future = self.call(|host| host.pick_button(cx)).unwrap_or_else(none);
        self.guard(future, || None)
    }

    /// [`Host::templates`]; none when it panics.
    pub(crate) fn templates(&self, cx: &mut App) -> HostFuture<Vec<TemplateHit>> {
        let future = self.call(|host| host.templates(cx)).unwrap_or_else(none);
        self.guard(future, Vec::new)
    }

    /// [`Host::template`]; nothing when it panics.
    pub(crate) fn template(&self, id: &str, cx: &mut App) -> HostFuture<Option<Vec<u8>>> {
        let future = self.call(|host| host.template(id, cx)).unwrap_or_else(none);
        self.guard(future, || None)
    }

    /// [`Host::shared_open`]; nothing when it panics.
    pub(crate) fn shared_open(&self, id: &str, cx: &mut App) -> HostFuture<Option<SharedDoc>> {
        let future = self.call(|host| host.shared_open(id, cx)).unwrap_or_else(none);
        self.guard(future, || None)
    }

    /// [`Host::keeps_shared`]; `false` when it panics.
    fn keeps_shared(&self) -> bool {
        self.call(|host| host.keeps_shared()).unwrap_or(false)
    }

    /// [`Host::shared_create`]; nothing when it panics.
    pub(crate) fn shared_create(&self, cx: &mut App) -> HostFuture<Option<NewShared>> {
        let future = self.call(|host| host.shared_create(cx)).unwrap_or_else(none);
        self.guard(future, || None)
    }

    /// [`Host::open_embed`]; `false` when it panics.
    pub fn open_embed(&self, embed: &Embed, cx: &mut App) -> bool {
        self.call(|host| host.open_embed(embed, cx)).unwrap_or(false)
    }

    /// [`Host::image`]; [`ImageLoad::Denied`] when it panics, and a
    /// pending image gives none when its future panics.
    pub fn image(&self, reference: &str) -> ImageLoad {
        match self.call(|host| host.image(reference)) {
            Some(ImageLoad::Pending(future)) => ImageLoad::Pending(self.guard(future, || None)),
            Some(load) => load,
            None => ImageLoad::Denied,
        }
    }
}

/// Opens a link as a click with the command modifier does. A link to
/// a block of this document is followed by the editor. Any other link
/// opens only when it is a web or mail address: with a host, through
/// [`Host::open_link`]; with none, through the platform. `true` when
/// the link was followed or opened.
pub(crate) fn open_link(
    state: &Entity<EditorState>,
    host: Option<&Hosted>,
    url: &str,
    cx: &mut App,
) -> bool {
    if state.update(cx, |state, cx| state.follow_block_link(url, cx)) {
        return true;
    }
    let Some(url) = crate::openable(url) else { return false };
    match host {
        Some(host) => host.open_link(&url, cx),
        None => {
            cx.open_url(&url);
            true
        }
    }
}

impl EditorView {
    /// Sends what needs the outside to `host`; `None` goes back to what
    /// an editor does without one. The view keeps it when it is given
    /// another state. The insert menu offers images and files only with
    /// a host.
    pub fn set_host(&mut self, host: Option<Hosted>, cx: &mut ui::Context<Self>) {
        let view = cx.weak_entity();
        let same = match (&self.custom.host, &host) {
            (Some(old), Some(new)) => old.same(new),
            _ => false,
        };
        let forgotten = (!same).then(|| self.custom.media.borrow_mut().forget_host());
        let old = std::mem::replace(
            &mut self.custom.host,
            host.map(|host| host.attach(&self.custom.guard, view, cx)),
        );
        // What the old host gave (images that may draw themselves, its
        // futures) and the host itself are app code: their drops are
        // caught too.
        let _ = catch_unwind(AssertUnwindSafe(move || drop((forgotten, old))));
        let takes = self.custom.host.is_some();
        let keeps = self.custom.host.as_ref().is_some_and(Hosted::keeps_shared);
        self.state.update(cx, |state, _| {
            (state.has_host, state.keeps_shared) = (takes, keeps);
        });
        self.drop_synced();
        cx.notify();
    }

    pub fn host(&self) -> Option<&Hosted> {
        self.custom.host.as_ref()
    }

    /// Opens `url` as a click on a link with the command modifier
    /// does. `true` when it was followed or opened.
    pub fn open_link(&mut self, url: &str, cx: &mut ui::Context<Self>) -> bool {
        let host = self.custom.host.clone();
        open_link(&self.state.clone(), host.as_ref(), url, cx)
    }
}
