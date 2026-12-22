// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What goes between the editor and its host (B29): the answers of
//! [`Host`] calls and what they are given.

use std::fmt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::task::Waker;

#[cfg(doc)]
use crate::host::Host;
use crate::host::HostFuture;

/// The answer to [`Host::image`].
#[non_exhaustive]
pub enum ImageLoad {
    Ready(ui::ImageSource),
    Pending(HostFuture<Option<ui::ImageSource>>),
    /// The reference is not one the host will show: a placeholder.
    Denied,
}

/// A shared document as the host keeps it (B53).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct SharedDoc {
    /// This editor's number among the replicas of the shared document:
    /// never used for it by another, as for any document.
    pub replica: u64,
    /// The document as it was saved; empty for a new one.
    pub bytes: Vec<u8>,
}

impl SharedDoc {
    pub fn new(replica: u64, bytes: Vec<u8>) -> Self {
        Self { replica, bytes }
    }
}

/// A new shared document that the host made room for (B53).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct NewShared {
    /// The app's ID for it, at most 256 bytes, never used before.
    pub id: String,
    /// This editor's number among its replicas.
    pub replica: u64,
}

impl NewShared {
    pub fn new(id: impl Into<String>, replica: u64) -> Self {
        Self { id: id.into(), replica }
    }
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
/// the host may set it from any thread, and each change wakes the
/// editor to draw it.
#[derive(Clone, Default)]
pub struct Progress(Arc<Shared>);

#[derive(Default)]
struct Shared {
    done: AtomicU32,
    waker: Mutex<Option<Waker>>,
}

impl fmt::Debug for Progress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Progress").field(&self.get()).finish()
    }
}

impl Progress {
    /// Sets the progress, held to 0..=1; a value that is not a number
    /// is taken as 0.
    pub fn set(&self, done: f32) {
        let done = if done.is_nan() { 0.0 } else { done.clamp(0.0, 1.0) };
        self.0.done.store(done.to_bits(), Ordering::Relaxed);
        let waker = self.0.waker.lock().ok().and_then(|mut waker| waker.take());
        if let Some(waker) = waker {
            waker.wake();
        }
    }

    pub fn get(&self) -> f32 {
        f32::from_bits(self.0.done.load(Ordering::Relaxed))
    }

    /// Wakes `waker` at the next change.
    pub(crate) fn wake_on_change(&self, waker: &Waker) {
        if let Ok(mut held) = self.0.waker.lock() {
            *held = Some(waker.clone());
        }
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

/// One template the host has.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct TemplateHit {
    pub id: String,
    pub title: String,
}

impl TemplateHit {
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self { id: id.into(), title: title.into() }
    }
}
