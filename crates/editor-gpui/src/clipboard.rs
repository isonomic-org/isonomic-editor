// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Copy, cut and paste through the platform clipboard. What is copied
//! is Markdown, with the same blocks as canonical JSON attached to it:
//! the typed payload, which loses nothing. Paste reads the payload when
//! it is there and can be read, and the text as Markdown when not.
//! Paste as plain text reads the text as it is. A copy also puts the
//! selection on the clipboard as HTML, for other apps, and a paste with
//! no payload reads HTML from elsewhere through the allow-list
//! (`paste_html`) before it falls back to the text.

use std::collections::HashMap;

use editor_commands as cmd;
use editor_model::Document;
use ui::{App, ClipboardItem, Context, Div, InteractiveElement as _, Stateful};

use crate::actions::{Copy, Cut, Paste, PastePlain};
use crate::preset::Preset;
use crate::{EditorState, EditorView};

/// What a copy puts on the clipboard: Markdown as the text, and the
/// typed payload, canonical JSON, attached to it. The payload is empty
/// when it would pass the paste size limit, which no editor would read
/// back: the text goes alone then (B41). `html` is the same selection
/// as HTML, for other apps, an app's blocks through their HTML form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Copied {
    pub markdown: String,
    pub payload: String,
    pub html: String,
}

/// Writes a copy to the clipboard: its text and payload, with its HTML
/// beside them when it has any.
pub(crate) fn write_copied(copied: Copied, cx: &mut App) {
    let html = copied.html.clone();
    match html.is_empty() {
        true => cx.write_to_clipboard(copied.into()),
        false => ui::base::write_clipboard_html(copied.into(), html, cx),
    }
}

impl From<Copied> for ClipboardItem {
    fn from(copied: Copied) -> Self {
        match copied.payload.is_empty() {
            true => Self::new_string(copied.markdown),
            false => Self::new_string_with_metadata(copied.markdown, copied.payload),
        }
    }
}

impl EditorState {
    /// The selection as Markdown, for the clipboard.
    pub fn copy(&self) -> Option<String> {
        self.copy_with_payload().map(|copied| copied.markdown)
    }

    /// The selection as Markdown with its typed payload. A table in it
    /// whose rows are not all read yet is copied whole all the same.
    pub fn copy_with_payload(&self) -> Option<Copied> {
        self.copied(&HashMap::new())
    }

    /// The selection, its synced blocks with what `live` holds of their
    /// shared documents (B53).
    pub(crate) fn copied(&self, live: &HashMap<String, Document>) -> Option<Copied> {
        let fragment = cmd::copy_fragment(&self.selection_document(), &self.selection)?;
        let fragment = crate::synced_edits::freshened(fragment, live);
        let shown = editor_formats::expand_synced(&fragment, &|id| live.get(id).cloned());
        let payload = editor_formats::to_json_string(&fragment);
        let payload = match payload.len() > fragment.limits().paste_bytes {
            true => String::new(),
            false => payload,
        };
        Some(Copied {
            // Readable for other apps; the payload beside it is lossless.
            markdown: editor_formats::to_markdown_with(
                &shown,
                editor_formats::MarkdownMode::Readable,
                self.specs.forms(),
            ),
            payload,
            html: editor_formats::to_html_with(&shown, self.specs.forms()),
        })
    }

    /// The selection as HTML, as a copy gives it, with the table rows it
    /// takes read first.
    pub fn copy_html(&mut self, cx: &App) -> Option<String> {
        self.read_selected();
        self.copy_live(cx).map(|copied| copied.html)
    }

    /// Copies the selection and removes it.
    pub fn cut(&mut self, cx: &mut Context<Self>) -> Option<Copied> {
        self.read_selected();
        let copied = self.copy_live(cx)?;
        let doc = self.snapshot();
        self.run(cmd::delete_selection(&doc, &self.selection), cx);
        Some(copied)
    }

    /// Pastes Markdown at the selection: one line goes in as text,
    /// anything more as blocks. In a code block the text goes in as it
    /// is written.
    pub fn paste(&mut self, markdown: &str, cx: &mut Context<Self>) {
        // Over selected cells, a paste builds from their text (B36).
        self.read_cells();
        if self.paste_text_in_table(markdown, cx) {
            return;
        }
        let doc = self.snapshot();
        if cmd::pastes_as_written(&doc, &self.selection) {
            self.run(cmd::paste_as_written(&doc, &self.selection, markdown), cx);
            return;
        }
        let (registry, limits) = (doc.registry().clone(), doc.limits().clone());
        let read =
            editor_formats::from_markdown_with_limits(markdown, registry, self.store.ids(), limits);
        if let Ok(read) = read {
            self.paste_fragment(&doc, &read.doc, cx);
        }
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
        self.paste_clipboard(text, payload, None, cx);
    }

    /// Pastes what the clipboard holds: the typed payload when it reads
    /// as a document of this format, otherwise HTML from elsewhere when it
    /// holds anything, otherwise the text as Markdown.
    pub fn paste_clipboard(
        &mut self,
        text: &str,
        payload: Option<&str>,
        html: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        self.read_cells();
        let doc = self.snapshot();
        let read = payload
            .and_then(|payload| {
                editor_formats::from_json(payload, doc.registry().clone(), doc.limits().clone())
                    .ok()
            })
            .filter(|fragment| !fragment.root().is_empty());
        match read {
            Some(fragment) if self.selection.table().is_some() => {
                self.paste_in_table(&fragment, cx);
            }
            Some(fragment) => self.paste_fragment(&doc, &fragment, cx),
            None if html.is_some_and(|html| self.pasted_html(html, cx)) => {}
            None => self.paste(text, cx),
        }
    }

    /// Pastes text as it is: no Markdown is read, so nothing in it
    /// becomes a mark or a block type. One line goes in as text, more
    /// as paragraphs; in a code block, all of it goes in as its text.
    pub fn paste_plain(&mut self, text: &str, cx: &mut Context<Self>) {
        // Over selected cells, a paste builds from their text (B36).
        self.read_cells();
        if self.selection.table().is_some() {
            self.read_selected();
            let doc = self.snapshot();
            self.run(cmd::table_paste_plain(&doc, &self.selection, text), cx);
            return;
        }
        let doc = self.snapshot();
        if cmd::pastes_as_written(&doc, &self.selection) {
            self.run(cmd::paste_as_written(&doc, &self.selection, text), cx);
            return;
        }
        let (registry, limits) = (doc.registry().clone(), doc.limits().clone());
        let read =
            editor_formats::from_plain_text_with_limits(text, registry, self.store.ids(), limits);
        if let Ok(read) = read {
            self.paste_fragment(&doc, &read.doc, cx);
        }
    }

    /// Pastes HTML from elsewhere at the selection, read through the
    /// allow-list (`editor_formats::from_html`): structure and marks the
    /// model has are kept, everything else is left out with its text
    /// kept. Over selected cells it goes in cell by cell; in a code
    /// block its text goes in as written. HTML past the paste limit is
    /// refused, and HTML that holds nothing pastes nothing.
    pub fn paste_html(&mut self, html: &str, cx: &mut Context<Self>) {
        self.pasted_html(html, cx);
    }

    /// Pastes HTML as `paste_html` does, and says whether anything was
    /// pasted.
    fn pasted_html(&mut self, html: &str, cx: &mut Context<Self>) -> bool {
        self.read_cells();
        let doc = self.snapshot();
        let (registry, limits) = (doc.registry().clone(), doc.limits().clone());
        let read = editor_formats::from_html_with_limits(html, registry, self.store.ids(), limits);
        let Ok(read) = read else { return false };
        if read.doc.root().is_empty() {
            return false;
        }
        if self.selection.table().is_some() {
            self.paste_in_table(&read.doc, cx);
        } else if cmd::pastes_as_written(&doc, &self.selection) {
            let text = editor_formats::to_plain_text(&read.doc);
            let text = text.strip_suffix('\n').unwrap_or(&text);
            self.run(cmd::paste_as_written(&doc, &self.selection, text), cx);
        } else {
            self.paste_fragment(&doc, &read.doc, cx);
        }
        true
    }

    /// Pastes a fragment at the selection. A compact editor holds it to
    /// the types it offers first, and a shared document is held to those it
    /// can have (`editor_commands::restrict_fragment`).
    fn paste_fragment(&mut self, doc: &Document, fragment: &Document, cx: &mut Context<Self>) {
        let held;
        let fragment = if self.preset() == Preset::Compact || self.is_shared {
            held = cmd::restrict_fragment(fragment, &|kind| self.takes(kind));
            &held
        } else {
            fragment
        };
        let tx = cmd::insert_fragment(doc, &self.selection, fragment, self.store.ids());
        self.run(tx, cx);
    }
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
                let copied = this.state.update(cx, |state, cx| {
                    state.read_selected();
                    state.copy_live(cx)
                });
                if let Some(copied) = copied {
                    write_copied(copied, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &Cut, _, cx| {
                if let Some(copied) = this.state.update(cx, |state, cx| state.cut(cx)) {
                    write_copied(copied, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &Paste, _, cx| {
                let Some(item) = cx.read_from_clipboard() else { return };
                // Images and files go to the host; with none, the text
                // is pasted as before.
                if this.bring_in(crate::files_in::clipboard_files(&item), None, cx) {
                    return;
                }
                let Some(text) = item.text() else { return };
                let payload = item.metadata().cloned();
                let html = ui::base::read_clipboard_html(cx);
                this.state.update(cx, |state, cx| {
                    state.paste_clipboard(&text, payload.as_deref(), html.as_deref(), cx)
                });
            }))
            .on_action(cx.listener(|this, _: &PastePlain, _, cx| {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    this.state.update(cx, |state, cx| state.paste_plain(&text, cx));
                }
            }))
    }
}
