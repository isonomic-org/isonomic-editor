// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the editor asks of the application it runs in. The editor
//! never opens a URL, reads a path or fetches anything itself: it hands
//! images, files and links to a [`Host`]. A host with no capabilities,
//! [`NoHost`], gives a working text editor that shows placeholders.

use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;

use ui::{App, Image};

/// Work a host finishes later, on the editor's thread.
pub type HostTask<T> = Pin<Box<dyn Future<Output = T> + 'static>>;

/// Where an image stands for the host.
#[derive(Clone, Debug)]
pub enum ImageLoad {
    /// Its bytes, ready to draw.
    Ready(Arc<Image>),
    /// The host is fetching it; the editor asks again on a later frame.
    Loading,
    /// The host cannot show it; the editor draws a placeholder.
    Unavailable,
}

/// Where the bytes of a file given to the editor are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileSource {
    /// A path dropped from outside. The editor does not read it.
    Path(PathBuf),
    /// Bytes from the clipboard, such as a pasted image.
    Bytes(Arc<[u8]>),
}

/// A file dropped on or pasted into the editor, for the host to keep.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IncomingFile {
    /// Its name as given, or one the editor made up for pasted bytes.
    pub name: String,
    /// Its type, when the editor knows it (pasted images).
    pub mime: Option<String>,
    pub source: FileSource,
}

/// A file the host keeps, which a block can point at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileRef {
    /// What the host resolves later: an address or a key of its own.
    pub src: String,
    pub name: String,
    /// Its size in bytes, zero when not known.
    pub size: u64,
    /// Whether it is an image, drawn as one, or any other file.
    pub image: bool,
}

/// Why a host did not keep a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostError {
    /// This host keeps no files.
    Unsupported,
    /// The host tried and failed; the message is for the person.
    Failed(String),
}

/// The application's side of the editor.
pub trait Host: Send + Sync + 'static {
    /// The image a block's `src` names.
    fn resolve_image(&self, _src: &str) -> ImageLoad {
        ImageLoad::Unavailable
    }

    /// Keeps a file dropped or pasted into the editor; a block is made
    /// for it once it is kept.
    fn store_file(&self, _file: IncomingFile) -> HostTask<Result<FileRef, HostError>> {
        Box::pin(std::future::ready(Err(HostError::Unsupported)))
    }

    /// Opens a link, an address the editor has already checked is one
    /// it opens (see [`crate::openable`]). The default opens it through
    /// the platform.
    fn open_link(&self, url: &str, cx: &mut App) {
        cx.open_url(url);
    }
}

/// A host with no capabilities: images show placeholders, files
/// dropped or pasted are refused, and links open through the platform.
pub struct NoHost;

impl Host for NoHost {}
