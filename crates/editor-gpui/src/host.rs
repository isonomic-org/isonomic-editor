// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The host (B29): what an editor asks the app for when it needs the
//! outside. The editor never opens an address, reads a path or fetches
//! anything itself; every method has a default that denies, so an app
//! writes only what it has to offer. So far only links go through the
//! host; the other methods are not called yet.

use std::fmt;
use std::future::Future;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use ui::{App, Entity};

use crate::state::EditorState;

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
/// return at once. A call that panics counts as a denial: the editor
/// catches it and goes on.
pub trait Host: 'static {
    /// The image a reference names.
    fn image(&self, _reference: &str) -> ImageLoad {
        ImageLoad::Denied
    }

    /// Keeps a file or image that came in, for a reference to it.
    fn store(&self, _file: Incoming, _progress: Progress) -> HostFuture<Result<Stored, HostError>> {
        deny()
    }

    /// Lets the person choose files or images.
    fn pick(&self, _what: Pick) -> HostFuture<Vec<Incoming>> {
        none()
    }

    /// Opens a stored file. `true` when the host opened it.
    fn open_file(&self, _file: &Stored) -> bool {
        false
    }

    /// Opens an address a person clicked, which has passed the
    /// editor's list of schemes (`https`, `http`, `mailto`). `true`
    /// when the host opened it. Links to blocks of the document never
    /// come here; the editor follows them itself.
    fn open_link(&self, _url: &str) -> bool {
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

    /// The current label and state of one mention.
    fn mention(&self, _kind: &str, _id: &str) -> HostFuture<Option<MentionHit>> {
        none()
    }

    /// Opens what a mention names. `true` when the host opened it.
    fn open_mention(&self, _kind: &str, _id: &str) -> bool {
        false
    }
}

/// The answer to [`Host::image`].
#[non_exhaustive]
pub enum ImageLoad {
    Ready(ui::ImageSource),
    Pending(HostFuture<Option<ui::ImageSource>>),
    /// The reference is not one the host will show: a placeholder.
    Denied,
}

/// Why a host did not do what it was asked.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum HostError {
    /// The host does not offer it.
    Denied,
    /// It tried and failed, for the reason given.
    Failed(String),
}

impl fmt::Display for HostError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Denied => f.write_str("denied by the host"),
            Self::Failed(why) => write!(f, "the host failed: {why}"),
        }
    }
}

impl std::error::Error for HostError {}

/// What to choose in [`Host::pick`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Pick {
    Image,
    File,
}

/// Where the content of an [`Incoming`] file is. The editor never
/// reads a path.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Source {
    /// The bytes the clipboard gave.
    Bytes(Arc<[u8]>),
    /// The path the platform gave.
    Path(PathBuf),
}

/// A file or image that came in by paste, drop or [`Host::pick`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Incoming {
    pub name: String,
    pub mime: String,
    pub source: Source,
}

impl Incoming {
    pub fn new(name: impl Into<String>, mime: impl Into<String>, source: Source) -> Self {
        Self { name: name.into(), mime: mime.into(), source }
    }
}

/// A file the host kept: the reference only the host can read, and
/// the facts a block shows without asking again.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Stored {
    pub reference: String,
    pub name: String,
    pub mime: String,
    pub bytes: u64,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

impl Stored {
    pub fn new(
        reference: impl Into<String>,
        name: impl Into<String>,
        mime: impl Into<String>,
    ) -> Self {
        let (reference, name, mime) = (reference.into(), name.into(), mime.into());
        Self { reference, name, mime, bytes: 0, width: None, height: None }
    }

    pub fn bytes(mut self, bytes: u64) -> Self {
        self.bytes = bytes;
        self
    }

    /// An image's size in pixels.
    pub fn size(mut self, width: u32, height: u32) -> Self {
        (self.width, self.height) = (Some(width), Some(height));
        self
    }
}

/// How far a [`Host::store`] has come, from 0 to 1. Cheap to clone;
/// the host may set it from any thread.
#[derive(Clone, Debug, Default)]
pub struct Progress(Arc<AtomicU32>);

impl Progress {
    /// Sets the progress, held to 0..=1; a value that is not a number
    /// is taken as 0.
    pub fn set(&self, done: f32) {
        let done = if done.is_nan() { 0.0 } else { done.clamp(0.0, 1.0) };
        self.0.store(done.to_bits(), Ordering::Relaxed);
    }

    pub fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }
}

/// What an address points at, from [`Host::preview_link`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct LinkPreview {
    pub title: Option<String>,
    pub description: Option<String>,
    pub site: Option<String>,
    /// A reference to an image, as [`Stored::reference`].
    pub image: Option<String>,
}

impl LinkPreview {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn site(mut self, site: impl Into<String>) -> Self {
        self.site = Some(site.into());
        self
    }

    pub fn image(mut self, reference: impl Into<String>) -> Self {
        self.image = Some(reference.into());
        self
    }
}

/// One mention the host knows.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct MentionHit {
    pub kind: String,
    pub id: String,
    pub label: String,
    pub detail: Option<String>,
    /// The name of an icon of the component library.
    pub icon: Option<String>,
}

impl MentionHit {
    pub fn new(kind: impl Into<String>, id: impl Into<String>, label: impl Into<String>) -> Self {
        let (kind, id, label) = (kind.into(), id.into(), label.into());
        Self { kind, id, label, detail: None, icon: None }
    }

    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }
}

/// An app's host, shared by every editor given it, and the guard each
/// call runs behind. Cheap to clone.
#[derive(Clone)]
pub struct Hosted(Rc<dyn Host>);

impl fmt::Debug for Hosted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Hosted")
    }
}

impl Hosted {
    pub fn new(host: impl Host) -> Self {
        Self(Rc::new(host))
    }

    /// Whether two are the same host, made once and cloned.
    pub fn same(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }

    /// [`Host::open_link`]; a panic counts as `false`.
    pub fn open_link(&self, url: &str) -> bool {
        catch_unwind(AssertUnwindSafe(|| self.0.open_link(url))).unwrap_or(false)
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
        Some(host) => host.open_link(&url),
        None => {
            cx.open_url(&url);
            true
        }
    }
}

impl crate::EditorView {
    /// Sends what needs the outside to `host`; `None` goes back to what
    /// an editor does without one. The view keeps it when it is given
    /// another state.
    pub fn set_host(&mut self, host: Option<Hosted>) {
        self.custom.host = host;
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
