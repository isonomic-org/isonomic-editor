// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use editor_blocks::Specs;
use editor_gpui::EditorState;
use editor_model::{BlockId, Document, Selection};
use ui::{AnyView, App, AppContext as _, Entity, Subscription, Window};

use crate::change::Change;
use crate::command::{Command, replace_text};
use crate::error::Error;
use crate::inner::Inner;

/// What kind of editor to make.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Mode {
    /// A full page: every block type, a handle beside each block that
    /// opens its menu, and Enter splits a block.
    #[default]
    Document,
    /// A comment or a message composer: text, lists, to-dos, quotes
    /// and code only, no block handle, and Enter sends
    /// [`Change::Submitted`] (Shift-Enter splits).
    Compact,
}

/// How to make an [`Editor`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Options {
    /// This replica's number. Every replica that will ever edit the
    /// same document needs its own, never used again for it.
    pub replica: u64,
    pub mode: Mode,
    /// Selectable and copyable, with no way to change it. Updates from
    /// other replicas are still merged.
    pub read_only: bool,
    /// An app's own block types, added to the standard set.
    pub extensions: Option<crate::extend::Extensions>,
}

impl Options {
    pub fn new(replica: u64) -> Self {
        Self { replica, mode: Mode::Document, read_only: false, extensions: None }
    }

    pub fn mode(mut self, mode: Mode) -> Self {
        self.mode = mode;
        self
    }

    /// Gives the editor an app's own block types.
    pub fn extensions(mut self, extensions: crate::extend::Extensions) -> Self {
        self.extensions = Some(extensions);
        self
    }

    /// The block types an editor made with these options knows.
    pub(crate) fn specs(&self) -> Specs {
        if let Some(extensions) = &self.extensions {
            return extensions.specs.clone();
        }
        Specs::standard()
    }

    /// The views of the block types an editor made with these options
    /// knows.
    pub(crate) fn views(&self) -> editor_gpui::extend::BlockViews {
        if let Some(extensions) = &self.extensions {
            return extensions.views.clone();
        }
        editor_gpui::extend::BlockViews::default()
    }

    /// The host of an editor made with these options, if it has one.
    pub(crate) fn host(&self) -> Option<editor_gpui::host::Hosted> {
        if let Some(extensions) = &self.extensions {
            return extensions.host.clone();
        }
        None
    }

    /// The keys of an app an editor made with these options reads.
    pub(crate) fn keys(&self) -> editor_gpui::extend::AppKeys {
        if let Some(extensions) = &self.extensions {
            return extensions.keys.clone();
        }
        editor_gpui::extend::AppKeys::default()
    }

    /// The commands of an app an editor made with these options runs.
    pub(crate) fn commands(&self) -> editor_commands::Commands {
        if let Some(extensions) = &self.extensions {
            return extensions.commands.clone();
        }
        editor_commands::Commands::default()
    }

    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }
}

/// Where a replica is in a document's history: what it has seen.
/// Opaque bytes, to carry to another replica over any transport.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Version(Vec<u8>);

impl Version {
    pub fn from_bytes(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.0
    }
}

/// One document being edited, and the view that draws it.
///
/// A handle: clones point at the same editor. Calls that change it
/// take `&mut App`, calls that read it `&App`; a `Context` of any
/// entity, or a window's context, gives either.
#[derive(Clone)]
pub struct Editor {
    pub(crate) inner: Entity<Inner>,
}

impl Editor {
    /// An empty document.
    pub fn new(options: Options, cx: &mut App) -> Self {
        let (replica, specs) = (options.replica, options.specs());
        Self::make(options, cx, move |cx| cx.new(|cx| EditorState::new_with(specs, replica, cx)))
    }

    /// A new document holding what `markdown` says.
    pub fn from_markdown(markdown: &str, options: Options, cx: &mut App) -> Self {
        let (replica, specs) = (options.replica, options.specs());
        Self::make(options, cx, move |cx| {
            cx.new(|cx| EditorState::from_markdown_with(specs, markdown, replica, cx))
        })
    }

    /// A new document imported from another app's export: `text` read
    /// as `format` (`import::Format::from_name` or `sniff` tell which),
    /// with what the editor does not have, kept as text or as unknown
    /// blocks or left out, listed. Every block takes a fresh ID. Text
    /// past the paste limit, and canonical JSON that cannot be read,
    /// are refused with [`Error::Open`].
    pub fn import(
        text: &str,
        format: crate::import::Format,
        options: Options,
        cx: &mut App,
    ) -> Result<(Self, Vec<crate::import::Unknown>), Error> {
        let (replica, specs) = (options.replica, options.specs());
        let mut outcome = Err(Error::Open(String::new()));
        let state = cx.new(|cx| {
            match EditorState::imported_with(specs.clone(), text, format, replica, cx) {
                Ok((state, unknown)) => {
                    outcome = Ok(unknown);
                    state
                }
                Err(why) => {
                    outcome = Err(Error::Open(why.to_string()));
                    EditorState::new_with(specs, replica, cx)
                }
            }
        });
        let unknown = outcome?;
        Ok((Self::make(options, cx, move |_| state), unknown))
    }

    /// A document saved by [`Editor::save`], read on the calling
    /// thread.
    pub fn open(bytes: &[u8], options: Options, cx: &mut App) -> Result<Self, Error> {
        let state =
            EditorState::open_with(options.specs(), bytes, options.replica).map_err(open_error)?;
        Ok(Self::make(options, cx, move |cx| cx.new(|_| state)))
    }

    fn make(
        options: Options,
        cx: &mut App,
        state: impl FnOnce(&mut App) -> Entity<EditorState>,
    ) -> Self {
        let state = state(cx);
        let given = (options.specs(), options.views(), options.commands(), options.keys());
        let given = (given, options.host());
        let (mode, read_only) = (options.mode, options.read_only);
        let inner = cx.new(|cx| Inner::new(state, mode, read_only, given, cx));
        Self { inner }
    }

    pub(crate) fn state(&self, cx: &App) -> Entity<EditorState> {
        self.inner.read(cx).state.clone()
    }

    pub(crate) fn specs(&self, cx: &App) -> Specs {
        self.inner.read(cx).specs.clone()
    }

    pub(crate) fn read<R>(&self, cx: &App, read: impl FnOnce(&EditorState) -> R) -> R {
        read(self.inner.read(cx).state.read(cx))
    }

    /// The element to put in a window. It fills the width it is given
    /// and is as tall as the document.
    pub fn element(&self, cx: &App) -> AnyView {
        self.inner.read(cx).view.clone().into()
    }

    /// Gives the editor the keyboard.
    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        let view = self.inner.read(cx).view.clone();
        view.update(cx, |view, cx| view.focus_text(window, cx));
    }

    /// The document and its history as bytes, for [`Editor::open`] and
    /// [`Editor::load`].
    pub fn save(&self, cx: &App) -> Result<Vec<u8>, Error> {
        self.read(cx, |state| state.save()).map_err(|error| Error::Save(error.to_string()))
    }

    /// Puts a saved document in place of this one, in the same element
    /// and keeping every subscription, and sends [`Change::Loaded`].
    /// `replica` follows the rule of [`Options::replica`]: when other
    /// replicas may hold edits made after these bytes were saved, it
    /// must be a number this document has not used.
    pub fn load(&self, bytes: &[u8], replica: u64, cx: &mut App) -> Result<(), Error> {
        let specs = self.inner.read(cx).specs.clone();
        let state = EditorState::open_with(specs, bytes, replica).map_err(open_error)?;
        self.inner.update(cx, |inner, cx| inner.replace(state, cx));
        Ok(())
    }

    /// What this replica has seen, for another replica's
    /// [`Editor::updates_since`].
    pub fn version(&self, cx: &App) -> Version {
        Version(self.read(cx, |state| state.store().version()))
    }

    /// Everything a replica at `version` is missing, for its
    /// [`Editor::apply_update`].
    pub fn updates_since(&self, version: &Version, cx: &App) -> Result<Vec<u8>, Error> {
        self.read(cx, |state| state.store().export_since(&version.0))
            .map_err(|error| Error::Update(error.to_string()))
    }

    /// Merges updates from another replica and sends
    /// [`Change::Merged`], also when the updates held nothing new:
    /// compare [`Editor::version`] before and after to tell. Updates
    /// already merged change nothing, and so does any order of
    /// arrival: replicas that have merged the same updates show the
    /// same document. Allowed in a read-only editor. A text selection
    /// stays on its text: text put in before the caret, or right at
    /// it, moves the caret on.
    /// Updates are not checked against the document they came from:
    /// another document's bytes merge its blocks into this one.
    pub fn apply_update(&self, updates: &[u8], cx: &mut App) -> Result<(), Error> {
        let state = self.state(cx);
        state
            .update(cx, |state, cx| state.merge(updates, cx))
            .map(|_| ())
            .map_err(|error| Error::Update(error.to_string()))
    }

    /// The collapsed toggles, in document order. Folding belongs to
    /// the view, not the document: it is not saved with
    /// [`Editor::save`] or sent to other replicas, and every toggle
    /// starts open. An app that keeps it for its user saves these after
    /// each [`Change::Folded`] and gives them back with
    /// [`Editor::set_collapsed_toggles`].
    pub fn collapsed_toggles(&self, cx: &App) -> Vec<BlockId> {
        self.state(cx).read(cx).collapsed_toggles()
    }

    /// Collapses the given toggles and opens every other one. A block
    /// that is gone or is not a toggle is passed over.
    pub fn set_collapsed_toggles(&self, ids: impl IntoIterator<Item = BlockId>, cx: &mut App) {
        let state = self.state(cx);
        state.update(cx, |state, cx| state.set_collapsed_toggles(ids, cx));
    }

    /// Calls `on_change` after each [`Change`], until the returned
    /// subscription is dropped.
    pub fn subscribe(
        &self,
        cx: &mut App,
        mut on_change: impl FnMut(&Editor, &Change, &mut App) + 'static,
    ) -> Subscription {
        cx.subscribe(&self.inner, move |inner, change: &Change, cx| {
            on_change(&Editor { inner }, change, cx)
        })
    }

    /// Does what a [`Command`] says. `true` when that changed the
    /// document; `false` when it changed nothing: the editor is
    /// read-only, the edit was refused (a range off the text, or text
    /// over the document's limits), there was nothing to undo or redo,
    /// or the command only moves the selection or arms a mark for the
    /// next typed text. With the caret in a synced block, a command on
    /// the selection is its shared document's, as typing is; one that
    /// names a block is the page's.
    pub fn run(&self, command: Command, cx: &mut App) -> bool {
        let page = self.state(cx);
        if let Command::Undo | Command::Redo = command {
            // The next step may be the page's or a shared document's.
            let can = match command {
                Command::Undo => self.can_undo(cx),
                _ => self.can_redo(cx),
            };
            page.update(cx, |state, cx| match command {
                Command::Undo => state.undo(cx),
                _ => state.redo(cx),
            });
            return can;
        }
        let inside = match command.names_a_block() {
            true => None,
            false => page.read(cx).inside_shared().cloned(),
        };
        let state = inside.unwrap_or(page);
        let before = state.read(cx).store().version();
        state.update(cx, |state, cx| match command {
            Command::InsertText(text) => state.insert_text(&text, cx),
            Command::Newline => state.newline(cx),
            Command::Backspace => state.backspace(false, cx),
            Command::Delete => state.delete(false, cx),
            Command::Indent => state.indent(cx),
            Command::Outdent => state.outdent(cx),
            Command::ToggleMark(mark) => state.toggle_mark(mark.kind(), cx),
            Command::ToggleTodo(id) => state.toggle_todo(id, cx),
            Command::ReplaceText { block, range, with } => {
                let doc = state.snapshot();
                if let Some(tx) = replace_text(&doc, block, range, &with) {
                    state.apply(tx, cx);
                }
            }
            Command::Undo | Command::Redo => {}
            Command::TurnIntoSynced => {
                state.turn_into_synced(cx);
            }
            Command::InsertSynced(id) => {
                state.insert_synced(&id, cx);
            }
            Command::Unsync(block) => {
                state.unsync(block, cx);
            }
            Command::SelectAll => state.select_all(cx),
            Command::InsertEmbed(embed) => {
                state.insert_embed(&embed, cx);
            }
            Command::InsertButton { label, action, args } => {
                if let Some(args) = args.value() {
                    let button = editor_model::ActionButton::new(label, action).args(args);
                    state.insert_button(&button, cx);
                }
            }
            Command::InsertFragment(fragment) => {
                state.insert_fragment(&fragment, cx);
            }
            Command::PasteHtml(html) => state.paste_html(&html, cx),
            Command::Custom { name, args } => {
                if let Some(args) = args.value() {
                    state.run_command(&name, &args, None, cx);
                }
            }
        });
        state.read(cx).store().version() != before
    }

    pub fn can_undo(&self, cx: &App) -> bool {
        self.read(cx, |state| state.can_undo_any(cx) && !state.is_read_only())
    }

    pub fn can_redo(&self, cx: &App) -> bool {
        self.read(cx, |state| state.can_redo_any(cx) && !state.is_read_only())
    }

    pub fn selection(&self, cx: &App) -> Selection {
        self.read(cx, |state| state.selection().clone())
    }

    /// Moves the selection. One that points at no text or no block is
    /// put back on the document's first text.
    pub fn select(&self, selection: Selection, cx: &mut App) {
        let state = self.state(cx);
        state.update(cx, |state, cx| state.select(selection, cx));
    }

    pub fn is_read_only(&self, cx: &App) -> bool {
        self.inner.read(cx).read_only
    }

    pub fn set_read_only(&self, read_only: bool, cx: &mut App) {
        self.inner.update(cx, |inner, cx| {
            inner.read_only = read_only;
            inner.sync_preset(cx);
        });
    }

    pub fn mode(&self, cx: &App) -> Mode {
        self.inner.read(cx).mode
    }

    pub fn set_mode(&self, mode: Mode, cx: &mut App) {
        self.inner.update(cx, |inner, cx| {
            inner.mode = mode;
            inner.sync_preset(cx);
        });
    }

    /// The document as it is now, every table cell in it, also while
    /// the editor is still reading the cells of a document it opened.
    pub fn document(&self, cx: &App) -> Document {
        self.read(cx, |state| state.document())
    }

    pub fn markdown(&self, cx: &App) -> String {
        editor_formats::to_markdown(&self.document(cx))
    }

    /// The selection as HTML, as a copy gives it to other apps, an
    /// app's blocks through their type's HTML form; `None` when nothing
    /// is selected that copies.
    pub fn selection_html(&self, cx: &mut App) -> Option<String> {
        self.state(cx).update(cx, |state, cx| state.copy_html(cx))
    }

    /// The faults of the app's block views so far, one per type and
    /// kind of fault, with how often each happened (B27).
    pub fn faults(&self, cx: &App) -> Vec<crate::extend::Fault> {
        self.inner.read(cx).view.read(cx).faults()
    }

    /// Whether blocks of type `kind` are drawn as unknown blocks
    /// because its view panicked or was too slow.
    pub fn is_suspended(&self, kind: &str, cx: &App) -> bool {
        let kind = editor_model::BlockKind::new(kind);
        self.inner.read(cx).view.read(cx).is_suspended(&kind)
    }

    /// Lets type `kind`'s view draw its blocks again. `true` when it
    /// was suspended.
    pub fn resume(&self, kind: &str, cx: &mut App) -> bool {
        let kind = editor_model::BlockKind::new(kind);
        let view = self.inner.read(cx).view.clone();
        view.update(cx, |view, cx| view.resume(&kind, cx))
    }

    /// The given blocks, with what is nested in them, as a fragment: a
    /// template for the app to keep and put in with
    /// [`Command::InsertFragment`]. `None` when none of them is in the
    /// document.
    pub fn fragment(&self, blocks: &[BlockId], cx: &App) -> Option<Vec<u8>> {
        self.read(cx, |state| state.fragment(blocks))
    }

    /// The canonical JSON form.
    pub fn json(&self, cx: &App) -> String {
        editor_formats::to_json_string(&self.document(cx))
    }
}

fn open_error(error: impl ToString) -> Error {
    Error::Open(error.to_string())
}

#[cfg(test)]
mod grows {
    use super::*;

    fn grows(editor: &Editor, cx: &App) -> bool {
        editor.inner.read(cx).state.read(cx).grows()
    }

    #[ui::test]
    fn a_compact_editor_grows_read_only_or_not(cx: &mut ui::TestAppContext) {
        cx.update(crate::init);
        let options = Options::new(1).mode(Mode::Compact).read_only(true);
        let editor = cx.update(|cx| Editor::from_markdown("hi\n", options, cx));
        assert!(cx.read(|cx| grows(&editor, cx)), "read-only compact grows");
        cx.update(|cx| editor.set_read_only(false, cx));
        assert!(cx.read(|cx| grows(&editor, cx)));
        cx.update(|cx| editor.set_read_only(true, cx));
        assert!(cx.read(|cx| grows(&editor, cx)));
        let document =
            cx.update(|cx| Editor::from_markdown("hi\n", Options::new(2).read_only(true), cx));
        assert!(!cx.read(|cx| grows(&document, cx)), "a document fills its parent");
    }
}

#[cfg(test)]
#[path = "folds_tests.rs"]
mod folds_tests;
