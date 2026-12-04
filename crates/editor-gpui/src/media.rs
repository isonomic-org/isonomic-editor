// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Images, files and bookmarks: blocks that show what the host keeps.
//! Files dropped from outside and images pasted go to the host, and a
//! block is made for each one it keeps. A web address pasted into an
//! empty paragraph becomes a bookmark.

use std::sync::Arc;

use editor_commands::DropPlace;
use editor_model::{BlockDraft, BlockId, Intent, Op, Selection, Transaction, kinds};
use ui::{App, Context, ExternalPaths, ImageFormat};

use crate::host::{FileRef, FileSource, Host, IncomingFile};
use crate::preset::Preset;
use crate::state::{EditorEvent, EditorState};

impl EditorState {
    /// The application's side of the editor.
    pub fn host(&self) -> Arc<dyn Host> {
        self.host.clone()
    }

    /// Gives the editor a host for images, files and links.
    pub fn set_host(&mut self, host: Arc<dyn Host>, cx: &mut Context<Self>) {
        self.host = host;
        cx.notify();
    }

    /// Draws again, for a host whose image has finished loading.
    pub fn media_ready(&mut self, cx: &mut Context<Self>) {
        cx.notify();
    }

    /// Hands files to the host, in order, and makes a block for each it
    /// keeps at `place`, the next after the one before, or after the
    /// block the selection is in. A file it does not keep is reported
    /// with [`EditorEvent::FileRefused`].
    pub fn receive_files(
        &mut self,
        files: Vec<IncomingFile>,
        place: Option<DropPlace>,
        cx: &mut Context<Self>,
    ) {
        if !self.takes_files() || files.is_empty() {
            return;
        }
        let host = self.host.clone();
        let head = self.selection.head().map(|at| DropPlace::After(at.block));
        let mut place = place.or(head);
        cx.spawn(async move |this, cx| {
            for file in files {
                let name = file.name.clone();
                let kept = host.store_file(file).await;
                // The editor may have changed while the host worked.
                let done = this.update(cx, |state, cx| match kept {
                    Ok(file) if !state.takes_files() => cx.emit(EditorEvent::FileUnused(file)),
                    Ok(file) => {
                        if let Some(id) = state.insert_file(place, &file, cx) {
                            place = Some(DropPlace::After(id));
                        }
                    }
                    Err(error) => cx.emit(EditorEvent::FileRefused { name, error }),
                });
                if done.is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    /// Whether files dropped or pasted become blocks: not when
    /// read-only, nor under a preset without a block menu.
    fn takes_files(&self) -> bool {
        !self.is_read_only() && self.preset().has_block_menu()
    }

    /// Makes an image or file block for a file the host keeps at
    /// `place`, or at the end. The block is selected. `None`, and
    /// nothing made, when the editor does not take files.
    pub fn insert_file(
        &mut self,
        place: Option<DropPlace>,
        file: &FileRef,
        cx: &mut Context<Self>,
    ) -> Option<BlockId> {
        if !self.takes_files() {
            return None;
        }
        let id = editor_model::IdSource::next_id(self.store.ids());
        let draft = match file.image {
            true => BlockDraft::new(id, kinds::IMAGE).prop("alt", file.name.as_str()),
            false => BlockDraft::new(id, kinds::FILE)
                .prop("name", file.name.as_str())
                .prop("size", i64::try_from(file.size).unwrap_or(i64::MAX)),
        };
        let draft = draft.prop("src", file.src.as_str());
        self.insert_at(place, draft, cx).then_some(id)
    }

    /// A web address pasted at a caret in an empty paragraph of a full
    /// page becomes a bookmark of it. `false` when it is not one.
    pub(crate) fn paste_bookmark(&mut self, text: &str, cx: &mut Context<Self>) -> bool {
        let url = text.trim();
        let web = ["https://", "http://"].iter().any(|s| url.to_ascii_lowercase().starts_with(s));
        if !web || url.contains(char::is_whitespace) || self.preset() != Preset::Document {
            return false;
        }
        let Some(at) = self.selection.head().filter(|_| self.selection.is_caret()) else {
            return false;
        };
        let doc = self.snapshot();
        let empty = doc.get(at.block).is_some_and(|block| {
            block.kind.is(kinds::PARAGRAPH) && block.content.is_empty() && block.children.is_empty()
        });
        if !empty {
            return false;
        }
        let ops = vec![
            Op::SetKind { id: at.block, kind: editor_model::BlockKind::new(kinds::BOOKMARK) },
            Op::SetProp { id: at.block, key: "url".into(), value: Some(url.into()) },
        ];
        let tx = Transaction {
            ops,
            selection: Some(Selection::Blocks(vec![at.block])),
            intent: Intent::Command,
        };
        self.run(Some(tx), cx)
    }

    fn insert_at(
        &mut self,
        place: Option<DropPlace>,
        block: BlockDraft,
        cx: &mut Context<Self>,
    ) -> bool {
        let doc = self.snapshot();
        let place = place.filter(|place| doc.contains(place.block()));
        let index = |id| doc.index_in_parent(id).unwrap_or(0);
        let (parent, index) = match place {
            Some(DropPlace::Before(id)) => (doc.parent(id), index(id)),
            Some(DropPlace::After(id)) => (doc.parent(id), index(id) + 1),
            Some(DropPlace::Into(id)) => (Some(id), 0),
            None => (None, doc.root().len()),
        };
        let id = block.id;
        let tx = Transaction {
            ops: vec![Op::InsertBlock { parent, index, block }],
            selection: Some(Selection::Blocks(vec![id])),
            intent: Intent::Command,
        };
        self.run(Some(tx), cx)
    }
}

/// The files of a drop from outside, for the host.
pub(crate) fn dropped(paths: &ExternalPaths) -> Vec<IncomingFile> {
    paths
        .paths()
        .iter()
        .map(|path| IncomingFile {
            name: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            mime: None,
            source: FileSource::Path(path.clone()),
        })
        .collect()
}

/// A pasted image, for the host, named for its format.
pub(crate) fn pasted_image(image: &ui::Image) -> IncomingFile {
    let (ext, mime) = match image.format {
        ImageFormat::Png => ("png", "image/png"),
        ImageFormat::Jpeg => ("jpg", "image/jpeg"),
        ImageFormat::Webp => ("webp", "image/webp"),
        ImageFormat::Gif => ("gif", "image/gif"),
        ImageFormat::Svg => ("svg", "image/svg+xml"),
        ImageFormat::Bmp => ("bmp", "image/bmp"),
        ImageFormat::Tiff => ("tiff", "image/tiff"),
        _ => ("img", "application/octet-stream"),
    };
    IncomingFile {
        name: format!("pasted.{ext}"),
        mime: Some(mime.to_owned()),
        source: FileSource::Bytes(image.bytes.clone().into()),
    }
}

/// A block's text prop, empty when it has none.
pub(crate) fn text_prop<'a>(block: &'a editor_model::Block, key: &str) -> &'a str {
    block.props.get(key).and_then(editor_model::PropValue::as_text).unwrap_or("")
}

/// Whether a block shows something the host keeps.
pub fn is_media(kind: &str) -> bool {
    [kinds::IMAGE, kinds::FILE, kinds::BOOKMARK].contains(&kind)
}

/// Opens what a file or bookmark block points at, through the host.
pub(crate) fn open_block(state: &ui::Entity<EditorState>, id: BlockId, cx: &mut App) {
    let (host, doc) = {
        let state = state.read(cx);
        (state.host(), state.snapshot())
    };
    let Some(block) = doc.get(id) else { return };
    let target = match block.kind.as_str() {
        kinds::BOOKMARK => text_prop(block, "url"),
        _ => text_prop(block, "src"),
    };
    if let Some(url) = crate::openable(target) {
        host.open_link(&url, cx);
    }
}

/// A short size for a person: bytes, KB, MB or GB.
pub fn file_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut size = bytes as f64;
    let mut unit = 0;
    while size >= 1024. && unit + 1 < UNITS.len() {
        size /= 1024.;
        unit += 1;
    }
    match unit {
        0 => format!("{bytes} B"),
        _ => format!("{size:.1} {}", UNITS[unit]),
    }
}
