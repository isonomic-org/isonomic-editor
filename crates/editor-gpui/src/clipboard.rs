// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Copy, cut and paste through the platform clipboard. What is copied
//! is Markdown, with the same blocks as canonical JSON attached to it:
//! the typed payload, which loses nothing. Paste reads the payload when
//! it is there and can be read, and the text as Markdown when not.
//! Paste as plain text reads the text as it is.

use editor_commands as cmd;
use editor_model::Document;
use ui::{ClipboardEntry, ClipboardItem, Context, Div, InteractiveElement as _, Stateful};

use ui::ExternalPaths;

use crate::actions::{Copy, Cut, Paste, PastePlain};
use crate::preset::Preset;
use crate::state::{EditorEvent, PasteNotice};
use crate::{EditorState, EditorView};

/// What a copy puts on the clipboard: Markdown as the text, and the
/// typed payload, canonical JSON, attached to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Copied {
    pub markdown: String,
    pub payload: String,
}

impl Copied {
    fn item(self) -> ClipboardItem {
        ClipboardItem::new_string_with_metadata(self.markdown, self.payload)
    }
}

impl EditorState {
    /// The selection as Markdown, for the clipboard.
    pub fn copy(&self) -> Option<String> {
        self.copy_with_payload().map(|copied| copied.markdown)
    }

    /// The selection as Markdown with its typed payload.
    pub fn copy_with_payload(&self) -> Option<Copied> {
        let fragment = cmd::copy_fragment(&self.snapshot(), &self.selection)?;
        Some(Copied {
            markdown: editor_formats::to_markdown(&fragment),
            payload: editor_formats::to_json_string(&fragment),
        })
    }

    /// Copies the selection and removes it.
    pub fn cut(&mut self, cx: &mut Context<Self>) -> Option<Copied> {
        let copied = self.copy_with_payload()?;
        let doc = self.snapshot();
        self.run(cmd::delete_selection(&doc, &self.selection), cx);
        Some(copied)
    }

    /// Pastes Markdown at the selection: one line goes in as text,
    /// anything more as blocks.
    pub fn paste(&mut self, markdown: &str, cx: &mut Context<Self>) {
        let doc = self.snapshot();
        if self.too_large(&doc, markdown, cx) || self.paste_bookmark(markdown, cx) {
            return;
        }
        let fragment =
            editor_formats::from_markdown(markdown, doc.registry().clone(), self.store.ids());
        self.paste_fragment(&doc, &fragment, cx);
    }

    /// Pastes what was copied: the typed payload when it reads as a
    /// document of this format, otherwise the text as Markdown. The
    /// pasted blocks take fresh IDs.
    pub fn paste_with_payload(
        &mut self,
        text: &str,
        payload: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        let doc = self.snapshot();
        let read = payload.and_then(|payload| {
            editor_formats::from_json(payload, doc.registry().clone(), doc.limits().clone()).ok()
        });
        match read {
            Some(fragment) if !fragment.root().is_empty() => {
                self.paste_fragment(&doc, &fragment, cx)
            }
            _ => self.paste(text, cx),
        }
    }

    /// Pastes text as it is: no Markdown is read, so nothing in it
    /// becomes a mark or a block type. One line goes in as text, more
    /// as paragraphs.
    pub fn paste_plain(&mut self, text: &str, cx: &mut Context<Self>) {
        let doc = self.snapshot();
        if self.too_large(&doc, text, cx) {
            return;
        }
        let fragment =
            editor_formats::from_plain_text(text, doc.registry().clone(), self.store.ids());
        self.paste_fragment(&doc, &fragment, cx);
    }

    /// Whether `text` is over the paste limit, which is then reported.
    fn too_large(&self, doc: &Document, text: &str, cx: &mut Context<Self>) -> bool {
        let limit = doc.limits().paste_bytes;
        let over = text.len() > limit && !self.is_read_only();
        if over {
            cx.emit(EditorEvent::PasteHeld(PasteNotice::TooLarge { bytes: text.len(), limit }));
        }
        over
    }

    /// Pastes a fragment at the selection. A compact editor holds it to
    /// the types it offers first (`editor_commands::restrict_fragment`),
    /// and reports what it left out or changed.
    fn paste_fragment(&mut self, doc: &Document, fragment: &Document, cx: &mut Context<Self>) {
        let preset = self.preset();
        if preset != Preset::Compact {
            let tx = cmd::insert_fragment(doc, &self.selection, fragment, self.store.ids());
            self.run(tx, cx);
            return;
        }
        let held = cmd::restrict_fragment(fragment, &|kind| preset.offers(kind));
        let tx = cmd::insert_fragment(doc, &self.selection, &held.fragment, self.store.ids());
        if self.run(tx, cx) && !held.is_whole() {
            let names = |kinds: &[editor_model::BlockKind]| {
                kinds.iter().map(|kind| kind.as_str().to_owned()).collect()
            };
            let (left_out, changed) = (names(&held.left_out), names(&held.changed));
            cx.emit(EditorEvent::PasteHeld(PasteNotice::Held { left_out, changed }));
        }
    }
}

/// The images and files on the clipboard, for the host. Text with them
/// is left: a copied image's name is not pasted as well.
fn clipboard_files(item: &ClipboardItem) -> Vec<crate::host::IncomingFile> {
    item.entries()
        .iter()
        .flat_map(|entry| match entry {
            ClipboardEntry::Image(image) => vec![crate::media::pasted_image(image)],
            ClipboardEntry::ExternalPaths(paths) => crate::media::dropped(paths),
            ClipboardEntry::String(_) => Vec::new(),
        })
        .collect()
}

impl EditorView {
    /// Answers the clipboard actions on the editor's element.
    pub(crate) fn clipboard_actions(
        &self,
        element: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        element
            .on_action(cx.listener(|this, _: &Copy, _, cx| {
                if let Some(copied) = this.state.read(cx).copy_with_payload() {
                    cx.write_to_clipboard(copied.item());
                }
            }))
            .on_action(cx.listener(|this, _: &Cut, _, cx| {
                if let Some(copied) = this.state.update(cx, |state, cx| state.cut(cx)) {
                    cx.write_to_clipboard(copied.item());
                }
            }))
            .on_action(cx.listener(|this, _: &Paste, _, cx| {
                let Some(item) = cx.read_from_clipboard() else { return };
                let files = clipboard_files(&item);
                if !files.is_empty() {
                    return this.state.update(cx, |state, cx| state.receive_files(files, None, cx));
                }
                let Some(text) = item.text() else { return };
                let payload = item.metadata().cloned();
                this.state.update(cx, |state, cx| {
                    state.paste_with_payload(&text, payload.as_deref(), cx)
                });
            }))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                // After the row the files were let go over.
                let at = window.mouse_position();
                let place = this.drop_place_at(at, window, cx);
                let files = crate::media::dropped(paths);
                this.state.update(cx, |state, cx| state.receive_files(files, place, cx));
            }))
            .on_action(cx.listener(|this, _: &PastePlain, _, cx| {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    this.state.update(cx, |state, cx| state.paste_plain(&text, cx));
                }
            }))
    }
}
