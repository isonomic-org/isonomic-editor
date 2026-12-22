// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashSet;

use editor_blocks::{Specs, normalizer};
use editor_commands as cmd;
use editor_model::{
    BlockDraft, BlockId, Content, Document, IdSource as _, Intent, MarkKind, Marks, Op, Position,
    Selection, Transaction, kinds,
};
use editor_store::Store;
use ui::{Context, EventEmitter};

use crate::block_menu::BlockMenu;
use crate::find::Find;
use crate::keys::SubmitPolicy;
use crate::menu::InsertMenu;
use crate::preset::Preset;

use editor_model::DEFAULT_HIGHLIGHT;

/// What an [`EditorState`] tells its observers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditorEvent {
    /// The document changed.
    Edited,
    /// Only the selection moved.
    SelectionChanged,
    /// Enter was pressed under [`SubmitPolicy::Submit`]; the document
    /// did not change.
    Submitted,
    /// Updates from another replica were merged by
    /// [`EditorState::merge`]. Sent in place of [`EditorEvent::Edited`],
    /// so a host that forwards its edits does not send them back.
    Merged,
    /// An app's view of a block type faulted in a way it had not yet
    /// (B27). Sent once per type and kind of fault.
    Faulted(crate::guard::Fault),
    /// The insert menu made an empty image or file block, for the view
    /// to ask its host to fill (B29).
    Choose { block: BlockId, what: crate::host::Pick },
    /// The insert menu made an embed with nothing chosen for it.
    ChooseEmbed { block: BlockId },
    /// The mention menu's query changed, for the view to ask its host;
    /// `asked` names the answer the state takes (B29).
    MentionQuery { query: String, asked: u64 },
    /// The insert menu made an empty bookmark, whose address field the
    /// view gives the keyboard.
    Address { block: BlockId },
}

/// One document being edited: its store, its selection and the marks
/// waiting for the next typed character.
pub struct EditorState {
    pub(crate) store: Store,
    pub(crate) selection: Selection,
    pub(crate) pending: Option<Marks>,
    /// Text the platform is still composing.
    pub(crate) composing: Option<crate::compose::Composing>,
    pub(crate) menu: Option<InsertMenu>,
    pub(crate) block_menu: Option<BlockMenu>,
    pub(crate) mention: Option<crate::mentions::MentionMenu>,
    /// How many mention searches were asked for; each answer names its own.
    pub(crate) mention_asks: u64,
    pub(crate) find: Option<Find>,
    pub(crate) announced: Option<crate::announce::Announcement>,
    /// A preview shown while the whole document loads: it moves the
    /// selection but changes nothing.
    pub(crate) read_only: bool,
    /// The toggles whose children are hidden: this view's, not the
    /// document's.
    pub(crate) collapsed: HashSet<BlockId>,
    /// How many times the collapsed toggles changed.
    pub(crate) folds: u64,
    pub(crate) submit: SubmitPolicy,
    /// Where the arrows last left a block selection; used only while
    /// it still gives the selection.
    pub(crate) block_range: Option<editor_commands::BlockRange>,
    pub(crate) preset: Preset,
    /// The block types the menus offer and the registry came from.
    pub(crate) specs: Specs,
    /// An app's commands, run by name.
    pub(crate) commands: editor_commands::Commands,
    /// Local changes so far, and the last grouped edit's block and key
    /// with the count after it (see `apply_grouped`).
    pub(crate) local_changes: u64,
    pub(crate) group: Option<(BlockId, String, u64)>,
    /// Whether the view is as tall as its text; see [`EditorState::grows`].
    pub(crate) grows: bool,
    /// Whether the view has a host (B29): images, files, bookmarks and
    /// mentions are offered only then.
    pub(crate) has_host: bool,
    /// The code block whose list of languages is open.
    pub(crate) language_picker: Option<BlockId>,
    /// The callout whose list of icons is open.
    pub(crate) icon_picker: Option<BlockId>,
    /// Blocks picked up by a handle, while its button is held.
    pub(crate) block_drag: Option<crate::drag::BlockDrag>,
    /// The document's revision after the last change made here that
    /// added, removed or moved blocks.
    pub(crate) shape_at: u64,
    /// Grows each time the store may have been changed from outside,
    /// after which nothing is known about what changed.
    pub(crate) outside: u64,
    /// The document as the selection was last settled on, so a selection
    /// in a table whose row or column has gone moves to the nearest
    /// cell of the table it was in.
    pub(crate) settled: Option<Document>,
    /// Where other replicas' people are (see `peers.rs`).
    pub(crate) presence: editor_store::Presence,
}

impl EventEmitter<EditorEvent> for EditorState {}

/// A table's first cell, by its first row and column.
fn first_cell(table: &editor_model::Table) -> editor_model::CellKey {
    match (table.rows().first(), table.columns().first()) {
        (Some(row), Some(column)) => editor_model::CellKey::new(*row, column.id),
        _ => editor_model::CellKey::new(editor_model::RowId(0), editor_model::ColumnId(0)),
    }
}

impl EditorState {
    /// An empty document. `replica` must be unique among the replicas
    /// that will ever edit it.
    pub fn new(replica: u64, cx: &mut Context<Self>) -> Self {
        Self::new_with(Specs::standard(), replica, cx)
    }

    /// An empty document of the types `specs` holds.
    pub fn new_with(specs: Specs, replica: u64, _cx: &mut Context<Self>) -> Self {
        let mut store = Store::new(specs.registry(), replica);
        store.set_normalizer(normalizer());
        let block = BlockDraft::new(store.ids().next_id(), kinds::PARAGRAPH);
        let first = Op::InsertBlock { parent: None, index: 0, block };
        let _ = store.apply_unrecorded(&Transaction::new(Intent::Command).op(first));
        Self::over_with(store, specs)
    }

    /// A document read from Markdown.
    pub fn from_markdown(markdown: &str, replica: u64, cx: &mut Context<Self>) -> Self {
        Self::from_markdown_with(Specs::standard(), markdown, replica, cx)
    }

    /// A document of the types `specs` holds, read from Markdown.
    pub fn from_markdown_with(
        specs: Specs,
        markdown: &str,
        replica: u64,
        _cx: &mut Context<Self>,
    ) -> Self {
        let registry = specs.registry();
        let mut store = Store::new(registry.clone(), replica);
        store.set_normalizer(normalizer());
        let doc = editor_formats::from_markdown(markdown, registry, store.ids());
        let tx = Transaction { ops: doc.insert_ops(), selection: None, intent: Intent::Command };
        let _ = store.apply_unrecorded(&tx);
        Self::over_with(store, specs)
    }

    /// An editor over an existing store.
    pub fn over(store: Store) -> Self {
        Self::over_with(store, Specs::standard())
    }

    /// A state over `store`, whose registry `specs` gave, that offers
    /// the types of `specs` in its menus. A store made with another registry
    /// offers types it may not know.
    pub fn over_with(store: Store, specs: Specs) -> Self {
        // A store opened from saved bytes has read no table cell yet
        // (B36): the view reads the rows it draws, and the rest in the
        // background.
        let mut state = Self {
            store,
            specs,
            commands: editor_commands::Commands::default(),
            local_changes: 0,
            group: None,
            selection: Selection::Blocks(Vec::new()),
            pending: None,
            composing: None,
            menu: None,
            block_menu: None,
            mention: None,
            mention_asks: 0,
            find: None,
            announced: None,
            read_only: false,
            collapsed: HashSet::new(),
            folds: 0,
            submit: SubmitPolicy::Newline,
            block_range: None,
            preset: Preset::Document,
            grows: false,
            has_host: false,
            language_picker: None,
            icon_picker: None,
            block_drag: None,
            shape_at: 0,
            outside: 0,
            settled: None,
            presence: Default::default(),
        };
        state.settle();
        state
    }

    /// The document as the view holds it. Opened from saved bytes, a
    /// table row whose cells are not read yet shows no cells here (B36);
    /// [`EditorState::document`] reads them.
    pub fn snapshot(&self) -> Document {
        self.store.snapshot()
    }

    /// The whole document, every table cell read, as exports need it. The
    /// same as [`EditorState::snapshot`] once the view has read every
    /// cell; before then it reads the rest of the cells into a copy.
    pub fn document(&self) -> Document {
        self.store.whole()
    }

    pub fn selection(&self) -> &Selection {
        &self.selection
    }

    pub fn markdown(&self) -> String {
        editor_formats::to_markdown(&self.document())
    }

    pub fn can_undo(&self) -> bool {
        self.store.can_undo()
    }

    /// The store, for sync and for agents. After changing it from
    /// outside, call [`EditorState::refresh`].
    pub fn store_mut(&mut self) -> &mut Store {
        self.outside += 1;
        &mut self.store
    }

    /// Call after the store changed from outside this state.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.outside += 1;
        self.settle();
        self.edited(cx);
    }

    /// The caret or the moving end of the selection.
    pub fn head(&self) -> Option<Position> {
        self.selection.head()
    }

    pub(crate) fn text_of(&self, id: BlockId) -> String {
        self.snapshot().get(id).map(|block| block.content.text().to_owned()).unwrap_or_default()
    }

    fn valid(doc: &Document, at: &Position) -> bool {
        doc.get(at.block).is_some_and(|block| {
            doc.registry().edits_text(block) && block.content.text().is_char_boundary(at.offset)
        })
    }

    /// Puts the selection back on existing text if a change removed
    /// what it pointed at.
    pub(crate) fn settle(&mut self) {
        let doc = self.snapshot();
        let before = self.settled.replace(doc.clone()).unwrap_or_else(|| doc.clone());
        // A selection in a table moves to the cells that are left (B37).
        if self.selection.table().is_some()
            && let Some(kept) = cmd::keep_selection(&before, &doc, &self.selection)
        {
            self.selection = kept;
        }
        // A held-back cell takes no caret (B38): it is selected whole. A
        // cell read after opening can turn out held back.
        let held = match &self.selection {
            Selection::CellText { table, cell, .. } => Some((*table, *cell)),
            _ => None,
        };
        if let Some((table, cell)) = held
            && cmd::table_of(&doc, table).is_some_and(|found| found.held_back(cell))
        {
            self.selection = Selection::cell(table, cell);
        }
        let ok = match &self.selection {
            Selection::Text { anchor, head } => {
                Self::valid(&doc, anchor) && Self::valid(&doc, head)
            }
            Selection::Blocks(blocks) => {
                !blocks.is_empty() && blocks.iter().all(|id| doc.contains(*id))
            }
            Selection::Cells { table, .. } => doc.contains(*table),
            Selection::CellText { table, cell, .. } => {
                cmd::table_of(&doc, *table).is_some_and(|found| found.has_cell(*cell))
            }
            _ => false,
        };
        if !ok {
            // The first text, a block's or the first cell of a table.
            let first = doc.flat().into_iter().find_map(|id| match doc.edits_text(id) {
                true => Some(Selection::caret(id, 0)),
                false => cmd::table_enter(&doc, id, cmd::Toward::Right).filter(|_| {
                    cmd::table_of(&doc, id).is_some_and(|t| !t.held_back(first_cell(t)))
                }),
            });
            self.selection = first.unwrap_or(Selection::Blocks(Vec::new()));
        }
        self.reveal_selection();
    }

    fn edited(&mut self, cx: &mut Context<Self>) {
        self.local_changes += 1;
        self.edited_as(EditorEvent::Edited, cx);
    }

    pub(crate) fn edited_as(&mut self, event: EditorEvent, cx: &mut Context<Self>) {
        self.prune_collapsed();
        self.follow_menu();
        self.follow_mention(cx);
        self.refind();
        cx.emit(event);
        cx.notify();
    }

    /// Notes a change that added, removed or moved blocks, or changed a
    /// table's rows or columns, after which the view lists its rows again.
    pub(crate) fn reshaped(&mut self, changes: &editor_model::Changes) {
        let blocks = changes.added.is_empty() && changes.removed.is_empty();
        if !(blocks && changes.moved.is_empty() && changes.rows.is_empty()) {
            self.shape_at = self.store.snapshot().revision();
        }
    }

    /// With cells selected, reads their rows, which an edit over them
    /// builds from (B36).
    pub(crate) fn read_cells(&mut self) {
        if matches!(self.selection, Selection::Cells { .. }) {
            self.read_selected();
        }
    }

    /// Moves the selection without editing.
    pub fn select(&mut self, selection: Selection, cx: &mut Context<Self>) {
        if self.selection != selection {
            self.selection = selection;
            self.settle();
            self.pending = None;
            self.follow_menu();
            self.follow_mention(cx);
            cx.emit(EditorEvent::SelectionChanged);
            cx.notify();
        }
    }

    /// Moves the head to a position; the anchor follows unless
    /// `extend` is set.
    pub fn move_head(&mut self, to: Position, extend: bool, cx: &mut Context<Self>) {
        let anchor = match (&self.selection, extend) {
            (Selection::Text { anchor, .. }, true) => *anchor,
            _ => to,
        };
        self.select(Selection::Text { anchor, head: to }, cx);
    }

    /// Applies a command's transaction. `false` when it did not apply.
    pub(crate) fn run(&mut self, tx: Option<Transaction>, cx: &mut Context<Self>) -> bool {
        self.run_mapped(tx, false, cx)
    }

    /// Runs a transaction. With `map`, a text selection the transaction
    /// does not replace follows the text it was on.
    pub(crate) fn run_mapped(
        &mut self,
        tx: Option<Transaction>,
        map: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(tx) = tx.filter(|_| !self.is_read_only()) else { return false };
        let kept = if map && tx.selection.is_none() { self.anchored() } else { None };
        let Ok(changes) = self.store.apply(&tx, Some(&self.selection)) else { return false };
        self.reshaped(&changes);
        if let Some(selection) = tx.selection {
            self.selection = selection;
        } else if let Some(selection) = kept.and_then(|kept| self.resolved(&kept)) {
            self.selection = selection;
        }
        self.settle();
        self.edited(cx);
        true
    }

    /// Types text at the selection, then lets an input rule fire.
    pub fn insert_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.read_cells();
        let doc = self.snapshot();
        let marks = self.pending.take();
        if self.run(cmd::insert_text(&doc, &self.selection, text, marks), cx) {
            self.typed(text, cx);
        }
    }

    pub fn backspace(&mut self, word: bool, cx: &mut Context<Self>) {
        self.read_cells();
        let unit = if word { cmd::Unit::Word } else { cmd::Unit::Grapheme };
        let doc = self.snapshot();
        self.run(cmd::delete_backward(&doc, &self.selection, unit), cx);
    }

    pub fn delete(&mut self, word: bool, cx: &mut Context<Self>) {
        self.read_cells();
        let unit = if word { cmd::Unit::Word } else { cmd::Unit::Grapheme };
        let doc = self.snapshot();
        self.run(cmd::delete_forward(&doc, &self.selection, unit), cx);
    }

    /// Enter: splits the block, or in a table goes to the cell below
    /// (B37), which only selects unless it adds or removes a row.
    pub fn newline(&mut self, cx: &mut Context<Self>) {
        let doc = self.snapshot();
        let tx = cmd::split_block(&doc, &self.selection, self.store.ids());
        match self.selection.table() {
            Some(_) => {
                self.run_key(tx, cx);
            }
            None => {
                self.run(tx, cx);
            }
        }
    }

    /// Tab: indents, or in a table goes to the next cell (B37).
    pub fn indent(&mut self, cx: &mut Context<Self>) {
        if self.tab_in_table(true, cx) {
            return;
        }
        let doc = self.snapshot();
        if self.run(cmd::indent(&doc, &self.selection), cx) {
            self.announce("Indented");
        }
    }

    /// Shift-Tab: outdents, or in a table goes to the cell before.
    pub fn outdent(&mut self, cx: &mut Context<Self>) {
        if self.tab_in_table(false, cx) {
            return;
        }
        let doc = self.snapshot();
        if self.run(cmd::outdent(&doc, &self.selection), cx) {
            self.announce("Outdented");
        }
    }

    /// Toggles a mark on the selection, or with a caret arms it for
    /// the next typed text.
    /// Turns the selection into an inline equation, or an inline
    /// equation back into its source to edit (`toggle_inline_equation`).
    pub fn toggle_equation(&mut self, cx: &mut Context<Self>) {
        let tx = cmd::toggle_inline_equation(&self.snapshot(), &self.selection);
        self.run(tx, cx);
    }

    pub fn toggle_mark(&mut self, kind: MarkKind, cx: &mut Context<Self>) {
        self.read_cells();
        let doc = self.snapshot();
        if !self.selection.is_caret() {
            // A highlight is added in its default color where there is
            // none, keeps any named color it had, and is taken away when
            // all of the selection has one.
            let tx = match kind {
                MarkKind::Highlight => {
                    cmd::toggle_highlight(&doc, &self.selection, DEFAULT_HIGHLIGHT)
                }
                _ => cmd::toggle_mark(&doc, &self.selection, kind, None),
            };
            self.run(tx, cx);
            return;
        }
        let Some(head) = self.head() else { return };
        let Some(Content::Inline(text)) = doc.get(head.block).map(|block| &block.content) else {
            return;
        };
        let mut marks = self.pending.take().unwrap_or_else(|| text.marks_at(head.offset));
        match marks.has(kind) {
            true => marks.clear(kind),
            false => {
                let value = (kind == MarkKind::Highlight).then_some(DEFAULT_HIGHLIGHT);
                marks.set(&editor_model::Mark::new(kind, value))
            }
        }
        self.pending = Some(marks);
        cx.notify();
    }

    /// Checks or unchecks a to-do.
    pub fn toggle_todo(&mut self, id: BlockId, cx: &mut Context<Self>) {
        let doc = self.snapshot();
        self.run(cmd::toggle_todo(&doc, id), cx);
    }

    pub fn undo(&mut self, cx: &mut Context<Self>) {
        if self.is_read_only() {
            return;
        }
        if let Some(undone) = self.store.undo() {
            self.reshaped(&undone.changes);
            self.selection = undone.selection.unwrap_or_else(|| self.selection.clone());
            self.settle();
            self.edited(cx);
        }
    }

    pub fn redo(&mut self, cx: &mut Context<Self>) {
        if self.is_read_only() {
            return;
        }
        if let Some(redone) = self.store.redo() {
            self.reshaped(&redone.changes);
            self.selection = redone.selection.unwrap_or_else(|| self.selection.clone());
            self.settle();
            self.edited(cx);
        }
    }

    pub fn select_all(&mut self, cx: &mut Context<Self>) {
        let doc = self.snapshot();
        if let Some(selection) = cmd::select_all(&doc, &self.selection) {
            self.select(selection, cx);
        }
    }
}
