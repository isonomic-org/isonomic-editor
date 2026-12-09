// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Images and files that come in by paste or by a drop from outside
//! the app (B29). With a host, each one becomes an empty image or file
//! block where it was pasted or dropped, all of them one undo step,
//! and goes to the host as the insert menu's choices do. Without a
//! host nothing comes in this way; a paste reads its text as before.

use std::path::Path;
use std::sync::Arc;

use editor_commands::{self as cmd, DropPlace};
use editor_model::{
    BlockDraft, BlockId, Document, IdSource as _, Intent, Op, Selection, Transaction, kinds,
};
use ui::{
    ClipboardEntry, ClipboardItem, Context, Div, DragMoveEvent, ExternalPaths,
    InteractiveElement as _, Stateful,
};

use crate::host::{Incoming, Source};
use crate::state::EditorState;
use crate::view::EditorView;

/// The most images and files one paste or drop brings in (B27); the
/// rest are left out.
pub const MOST_FILES_IN: usize = 32;

/// The most bytes of one pasted image (B27); a larger one is left
/// out. A file that comes as a path is the host's to measure.
pub const MOST_PASTED_BYTES: usize = 32 * 1024 * 1024;

/// What a clipboard item brings in as images and files: its files when
/// it holds any; else, when it holds no text, its images. A copy from
/// an editor, or text, pastes as text.
pub fn clipboard_files(item: &ClipboardItem) -> Vec<Incoming> {
    if item.metadata().is_some() {
        return Vec::new();
    }
    let paths: Vec<Incoming> = item
        .entries()
        .iter()
        .filter_map(|entry| match entry {
            ClipboardEntry::ExternalPaths(paths) => Some(paths.paths()),
            _ => None,
        })
        .flatten()
        .take(MOST_FILES_IN)
        .map(|path| path_file(path))
        .collect();
    let text = item.entries().iter().any(|entry| match entry {
        ClipboardEntry::String(text) => !text.text().is_empty(),
        _ => false,
    });
    if !paths.is_empty() || text {
        return paths;
    }
    let images = item.entries().iter().filter_map(|entry| match entry {
        ClipboardEntry::Image(image) => Some(image),
        _ => None,
    });
    images
        .filter(|image| !image.bytes.is_empty() && image.bytes.len() <= MOST_PASTED_BYTES)
        .take(MOST_FILES_IN)
        .map(|image| {
            let (format, bytes) = (image.format, Arc::from(image.bytes.as_slice()));
            Incoming::new(
                format!("image.{}", format.extension()),
                format.mime_type(),
                Source::Bytes(bytes),
            )
        })
        .collect()
}

/// A file the platform gave by its path, named and typed by the path
/// alone: the editor never reads it. A path with no file name, such as
/// `/`, is named `file`; a name that is not UTF-8 is read lossily.
pub fn path_file(path: &Path) -> Incoming {
    let name = path.file_name().map(|name| name.to_string_lossy().into_owned());
    let extension = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase());
    let mime = mime_of(extension.as_deref().unwrap_or_default());
    Incoming::new(name.unwrap_or_else(|| "file".to_owned()), mime, Source::Path(path.into()))
}

/// The media type a file's extension names; one it does not know is
/// `application/octet-stream`.
fn mime_of(extension: &str) -> &'static str {
    match extension {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "bmp" => "image/bmp",
        "tif" | "tiff" => "image/tiff",
        "avif" => "image/avif",
        "pdf" => "application/pdf",
        "txt" => "text/plain",
        "md" => "text/markdown",
        "csv" => "text/csv",
        "json" => "application/json",
        "zip" => "application/zip",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "mp4" => "video/mp4",
        "mov" => "video/quicktime",
        _ => "application/octet-stream",
    }
}

/// The block an incoming file goes into: an image for an image type,
/// otherwise a file.
fn kind_for(file: &Incoming) -> &'static str {
    match file.mime.starts_with("image/") {
        true => kinds::IMAGE,
        false => kinds::FILE,
    }
}

impl EditorState {
    /// Puts an empty image or file block for each of `files` at `at`,
    /// or at the selection as a paste puts blocks, as one undo step. A
    /// file whose block this editor does not take is left out. Gives
    /// the blocks made with the files that go into them; none when the
    /// editor is read-only or nothing could go in.
    pub(crate) fn insert_incoming(
        &mut self,
        files: Vec<Incoming>,
        at: Option<DropPlace>,
        cx: &mut Context<Self>,
    ) -> Vec<(BlockId, Incoming)> {
        let doc = self.snapshot();
        let takes = |file: &Incoming| self.takes_kind(&doc, kind_for(file));
        let files: Vec<Incoming> = files.into_iter().filter(takes).take(MOST_FILES_IN).collect();
        if self.is_read_only() || files.is_empty() {
            return Vec::new();
        }
        let tx = match at {
            Some(place) => self.drop_tx(&doc, &files, place),
            None => self.paste_tx(&doc, &files),
        };
        let Some(tx) = tx else { return Vec::new() };
        let made: Vec<BlockId> = tx
            .ops
            .iter()
            .filter_map(|op| match op {
                Op::InsertBlock { block, .. } if crate::media::is_media(&block.kind) => {
                    Some(block.id)
                }
                _ => None,
            })
            .collect();
        if made.len() != files.len() || !self.run(Some(tx), cx) {
            return Vec::new();
        }
        made.into_iter().zip(files).collect()
    }

    /// Whether this editor takes blocks of `kind` that come in: its
    /// document knows the type and its preset offers it.
    fn takes_kind(&self, doc: &Document, kind: &str) -> bool {
        doc.registry().is_known(&editor_model::BlockKind::new(kind)) && self.preset().offers(kind)
    }

    /// Whether files can come in at all: not read-only, and an image
    /// or a file block is taken.
    pub(crate) fn takes_files(&self) -> bool {
        let doc = self.snapshot();
        let any = [kinds::IMAGE, kinds::FILE].iter().any(|kind| self.takes_kind(&doc, kind));
        !self.is_read_only() && any
    }

    /// The blocks put in as a paste puts them: in place of a selected
    /// range, before or after the caret's block, or in place of an
    /// empty paragraph.
    fn paste_tx(&mut self, doc: &Document, files: &[Incoming]) -> Option<Transaction> {
        let mut fragment = Document::with_limits(doc.registry().clone(), doc.limits().clone());
        for (index, file) in files.iter().enumerate() {
            let block = BlockDraft::new(self.store.ids().next_id(), kind_for(file));
            fragment.apply(&Op::InsertBlock { parent: None, index, block }).ok()?;
        }
        cmd::insert_fragment(doc, &self.selection, &fragment, self.store.ids())
    }

    /// The blocks put in at a place a drop line showed; they are
    /// selected after.
    fn drop_tx(
        &mut self,
        doc: &Document,
        files: &[Incoming],
        place: DropPlace,
    ) -> Option<Transaction> {
        let (parent, base) = match place {
            DropPlace::Before(id) => (doc.parent(id), doc.index_in_parent(id)?),
            DropPlace::After(id) => (doc.parent(id), doc.index_in_parent(id)? + 1),
            DropPlace::Into(id) => (Some(id), 0),
        };
        let mut tx = Transaction::new(Intent::Paste);
        let mut made = Vec::new();
        for (offset, file) in files.iter().enumerate() {
            let block = BlockDraft::new(self.store.ids().next_id(), kind_for(file));
            made.push(block.id);
            tx = tx.op(Op::InsertBlock { parent, index: base + offset, block });
        }
        Some(tx.select(Selection::Blocks(made)))
    }
}

impl EditorView {
    /// Brings `files` in at `at`, or at the selection, and sends each
    /// to the host. `false`, changing nothing, with no host, in a
    /// read-only editor, or when none could go in.
    pub fn bring_in(
        &mut self,
        files: Vec<Incoming>,
        at: Option<DropPlace>,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.custom.host.is_none() || files.is_empty() {
            return false;
        }
        let made = self.state.update(cx, |state, cx| state.insert_incoming(files, at, cx));
        let any = !made.is_empty();
        for (block, file) in made {
            self.upload(block, file, cx);
        }
        any
    }

    /// Files dropped from outside at `at`. A drop with no place to go
    /// brings nothing in: `false`.
    #[doc(hidden)]
    pub fn drop_files(
        &mut self,
        paths: &[std::path::PathBuf],
        at: Option<DropPlace>,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(place) = at else { return false };
        let files = paths.iter().take(MOST_FILES_IN).map(|path| path_file(path));
        self.bring_in(files.collect(), Some(place), cx)
    }

    /// Whether files dragged in from outside would come in: with a
    /// host, into an editor that takes image or file blocks.
    fn takes_files(&self, cx: &ui::App) -> bool {
        self.custom.host.is_some() && self.state.read(cx).takes_files()
    }

    /// Where files dragged in from outside would go, while they are
    /// over the editor.
    pub fn file_drop_place(&self) -> Option<DropPlace> {
        self.custom.media.borrow().file_drop
    }

    /// Follows files dragged in from outside, showing where they would
    /// go, and brings them in where they are let go.
    pub(crate) fn file_drop_actions(
        &self,
        element: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        element
            .on_drag_move::<ExternalPaths>(cx.listener(
                |this, event: &DragMoveEvent<ExternalPaths>, window, cx| {
                    let at = event.event.position;
                    let over = event.bounds.contains(&at) && this.takes_files(cx);
                    let place = over.then(|| this.drop_place_at(at, window, cx)).flatten();
                    let changed = {
                        let mut media = this.custom.media.borrow_mut();
                        std::mem::replace(&mut media.file_drop, place) != place
                    };
                    if changed {
                        cx.notify();
                    }
                },
            ))
            .on_drop::<ExternalPaths>(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                let shown = this.custom.media.borrow_mut().file_drop.take();
                if !this.takes_files(cx) {
                    return;
                }
                let at = this.drop_place_at(window.mouse_position(), window, cx).or(shown);
                this.drop_files(paths.paths(), at, cx);
                cx.notify();
            }))
    }
}
