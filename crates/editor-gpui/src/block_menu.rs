// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The block handle and the block menu. A handle shows beside the row
//! under the pointer; pressing it selects the block and opens a menu
//! that turns the block into another type, duplicates, moves or
//! deletes it, or copies a link to it.

use editor_blocks::{MenuEntry, Specs};
use editor_commands as cmd;
use editor_model::{BlockId, BlockKind, ContentKind, Registry, Selection};
use ui::{Context, Pixels, Point, SharedString};

use crate::announce::kind_name;
use crate::state::EditorState;

/// The open block menu: the block it acts on and where it was opened.
#[derive(Clone, Debug, PartialEq)]
pub struct BlockMenu {
    pub block: BlockId,
    pub at: Point<Pixels>,
    /// The row Up and Down have moved to, which Enter does; none until
    /// a key moves.
    pub selected: Option<usize>,
    /// The rows the block's view gave, once asked; `None` before.
    pub items: Option<Vec<crate::extend::MenuItem>>,
    /// For the menu of a table's selected rows or columns, which shows
    /// only its `items`; `None` for a block's menu.
    pub lines: Option<crate::table_menu::TableLines>,
}

/// What a row of the block menu does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockAction {
    /// Turns the block into the type of this entry of
    /// [`turn_into_entries`].
    TurnInto(usize),
    Duplicate,
    MoveUp,
    MoveDown,
    Delete,
    /// Puts a link to the block on the clipboard: see [`block_link`].
    CopyLink,
    /// Sets the block's background to this of
    /// [`editor_blocks::BACKGROUNDS`], or clears it.
    Background(Option<usize>),
    /// Sets how the block's text sits in its width to this of
    /// [`editor_blocks::ALIGNMENTS`]; the first, start, clears it.
    Align(usize),
    /// Sets or turns over this of the registered tunes
    /// (`Registry::tunes`), an app's: a switch when the choice is none.
    Tune(usize, Option<usize>),
    /// Runs the command of this row its view gave
    /// ([`crate::extend::MenuItem`]) on the block.
    Custom(usize),
    /// Turns a table's header row, or its header column, on or off.
    HeaderRow,
    HeaderColumn,
    /// Moves the block into a new shared document, shown by a synced
    /// block in its place (B53).
    Share,
    /// Puts the synced block on the clipboard, to show it elsewhere too.
    CopySynced,
    /// Puts copies of what the synced block shows in its place.
    Unsync,
    /// Opens a code block's list of languages, with the keys on it.
    Language,
    /// Opens a callout's list of icons, with the keys on it.
    Icon,
}

pub use editor_commands::{block_link, linked_block};

impl EditorState {
    /// Follows a link to a block of this document: opens the toggles
    /// around the block and puts the caret at its start, or selects it
    /// when it has no text. `false`, changing nothing, when the link is
    /// not to a block here; a host may then open it itself.
    pub fn follow_block_link(&mut self, link: &str, cx: &mut Context<Self>) -> bool {
        let doc = self.snapshot();
        let Some(id) = linked_block(link).filter(|id| doc.contains(*id)) else { return false };
        if doc.edits_text(id) {
            self.go_to_block(id, cx);
        } else {
            let mut at = doc.parent(id);
            while let Some(parent) = at {
                self.set_collapsed(parent, false, cx);
                at = doc.parent(parent);
            }
            self.select(Selection::Blocks(vec![id]), cx);
        }
        true
    }
}

/// The types a block that holds text can be turned into: those of
/// the insert menu's entries that `registry`, the document's own,
/// declares as holding text. A type the document does not know is not
/// offered.
pub fn turn_into_entries(registry: &Registry) -> Vec<MenuEntry> {
    turn_into_entries_of(&Specs::standard(), registry)
}

/// As [`turn_into_entries`], from the insert menu of `specs`.
pub fn turn_into_entries_of(specs: &Specs, registry: &Registry) -> Vec<MenuEntry> {
    let holds_text =
        |kind: &BlockKind| registry.is_known(kind) && registry.content(kind) != ContentKind::None;
    specs.search("").into_iter().filter(|entry| holds_text(&BlockKind::new(entry.kind))).collect()
}

/// The block menu's rows, in order, for a block that holds text with
/// marks (`holds_text`) or one that holds no text, in a document of
/// `registry`: the types to turn it into, how its text sits in its
/// width, then what can be done to any block. A code block's menu,
/// which has no alignment rows, is not described here.
pub fn block_menu_rows(registry: &Registry, holds_text: bool) -> Vec<(SharedString, BlockAction)> {
    let kind = BlockKind::new(editor_model::kinds::PARAGRAPH);
    rows_of(&Specs::standard(), registry, (&kind, holds_text, holds_text), &[])
}

/// The rows for a block of `kind` that holds text (`holds_text`) and is
/// aligned (`aligns`), with the rows its view gave.
fn rows_of(
    specs: &Specs,
    registry: &Registry,
    (kind, holds_text, aligns): (&BlockKind, bool, bool),
    items: &[crate::extend::MenuItem],
) -> Vec<(SharedString, BlockAction)> {
    let turn = turn_into_entries_of(specs, registry).into_iter().enumerate();
    let turn = turn
        .filter(|_| holds_text)
        .map(|(at, entry)| (SharedString::new_static(entry.title), BlockAction::TurnInto(at)));
    // A view's rows go between the types and the editor's own.
    let shown = items.iter().take(crate::extend::MOST_MENU_ITEMS).enumerate();
    let custom = shown.map(|(at, item)| (item.title.clone(), BlockAction::Custom(at)));
    // The standard tunes the type takes, then an app's.
    let takes = |tune| registry.takes_tune(kind, tune);
    let aligns = aligns && takes(editor_blocks::ALIGN_TUNE);
    let tunes = crate::block_tunes::tune_rows(aligns, takes(editor_blocks::BACKGROUND_TUNE));
    let tunes = tunes.map(|(title, action)| (SharedString::new_static(title), action));
    let tunes = tunes.chain(crate::block_tunes::app_tune_rows(registry, kind));
    let actions = [
        ("Duplicate", BlockAction::Duplicate),
        ("Move up", BlockAction::MoveUp),
        ("Move down", BlockAction::MoveDown),
        ("Delete", BlockAction::Delete),
        ("Copy link", BlockAction::CopyLink),
    ];
    let actions = actions.map(|(title, action)| (SharedString::new_static(title), action));
    // A code block's language and a callout's icon, first.
    let picker = if kind.is(editor_model::kinds::CODE) {
        Some((SharedString::new_static("Language"), BlockAction::Language))
    } else if kind.is(editor_model::kinds::CALLOUT) {
        Some((SharedString::new_static("Icon"), BlockAction::Icon))
    } else {
        None
    };
    let turn = picker.into_iter().chain(turn);
    // A table's menu: its header switches, its background, then
    // duplicate, copy link and delete (B39).
    if registry.content(kind) == ContentKind::Table {
        let rows = crate::table_menu::header_rows().chain(custom).chain(tunes);
        let kept = [BlockAction::Duplicate, BlockAction::CopyLink, BlockAction::Delete];
        let kept = kept.map(|keep| actions.iter().find(|(_, a)| *a == keep).cloned());
        return rows.chain(kept.into_iter().flatten()).collect();
    }
    turn.chain(custom).chain(tunes).chain(actions).collect()
}

impl EditorState {
    pub fn block_menu(&self) -> Option<&BlockMenu> {
        self.block_menu.as_ref()
    }

    /// The rows of the open block menu, as it shows them: a view's
    /// rows are there once the menu has been drawn.
    pub fn open_block_menu_rows(&self) -> Vec<(SharedString, BlockAction)> {
        self.block_menu_rows()
    }

    /// The rows of the open block menu.
    pub(crate) fn block_menu_rows(&self) -> Vec<(SharedString, BlockAction)> {
        let Some(menu) = &self.block_menu else { return Vec::new() };
        if menu.lines.is_some() {
            // A table's row or column menu shows its rows alone.
            let items = menu.items.as_deref().unwrap_or_default().iter().enumerate();
            return items.map(|(at, item)| (item.title.clone(), BlockAction::Custom(at))).collect();
        }
        let doc = self.snapshot();
        let holds_text = doc.edits_text(menu.block);
        let Some(block) = doc.get(menu.block) else { return Vec::new() };
        let aligns = holds_text && crate::block_tunes::aligns(block);
        let items = menu.items.as_deref().unwrap_or_default();
        let mut rows =
            rows_of(&self.specs, doc.registry(), (&block.kind, holds_text, aligns), items);
        rows.extend(self.synced_rows(&doc, menu.block));
        rows
    }

    /// Moves the open block menu's row down or up by one, round from
    /// the last to the first. The first key picks the first or last.
    pub fn step_block_menu(&mut self, down: bool, cx: &mut Context<Self>) {
        let rows = self.block_menu_rows();
        let count = rows.len();
        let Some(menu) = self.block_menu.as_mut() else { return };
        if count == 0 {
            return;
        }
        let next = match (menu.selected, down) {
            (None, true) => 0,
            (None, false) => count - 1,
            (Some(at), true) => (at + 1) % count,
            (Some(at), false) => (at + count - 1) % count,
        };
        let title = rows[next].0.clone();
        let opening = menu.selected.is_none() && menu.lines.is_none();
        menu.selected = Some(next);
        if opening {
            self.announce(format!("Block menu, {title}"));
        } else {
            self.announce(title);
        }
        cx.notify();
    }

    /// What the open block menu's moved-to row does, if a key moved.
    pub fn selected_block_action(&self) -> Option<BlockAction> {
        let at = self.block_menu.as_ref()?.selected?;
        self.block_menu_rows().get(at).map(|(_, action)| *action)
    }

    /// Selects a block and opens its menu at `at`.
    pub fn open_block_menu(&mut self, block: BlockId, at: Point<Pixels>, cx: &mut Context<Self>) {
        if !self.snapshot().contains(block) || !self.preset().has_block_menu() {
            return;
        }
        self.menu = None;
        self.select(Selection::Blocks(vec![block]), cx);
        self.block_menu = Some(BlockMenu { block, at, selected: None, items: None, lines: None });
        self.announce("Block menu");
        cx.notify();
    }

    pub fn close_block_menu(&mut self, cx: &mut Context<Self>) {
        if self.block_menu.take().is_some() {
            cx.notify();
        }
    }

    /// Does what a row of the open block menu does, to its block, and
    /// closes the menu.
    pub fn choose_block_action(&mut self, action: BlockAction, cx: &mut Context<Self>) -> bool {
        let Some(menu) = self.block_menu.take() else { return false };
        cx.notify();
        if let BlockAction::Custom(at) = action {
            let items = menu.items.unwrap_or_default();
            let Some(item) = items.get(at).filter(|item| item.enabled) else { return false };
            return self.run_command(&item.command, &item.args, Some(menu.block), cx);
        }
        if let BlockAction::HeaderRow | BlockAction::HeaderColumn = action {
            return self.switch_header(menu.block, action, cx);
        }
        match action {
            BlockAction::Language => return self.open_picker(menu.block, true, cx),
            BlockAction::Icon => return self.open_picker(menu.block, false, cx),
            _ => {}
        }
        let selection = Selection::Blocks(vec![menu.block]);
        self.select(selection.clone(), cx);
        match action {
            BlockAction::Share => return self.turn_into_synced(cx),
            BlockAction::Unsync => return self.unsync(menu.block, cx),
            _ => {}
        }
        // A duplicate copies every cell of a table in it.
        self.read_tables_in(&[menu.block]);
        let doc = self.snapshot();
        let mut said = None;
        let tx = match action {
            BlockAction::TurnInto(index) => {
                let entries = turn_into_entries_of(&self.specs, doc.registry());
                let Some(entry) = entries.into_iter().nth(index) else { return false };
                said = Some(format!("Turned into {}", kind_name(entry.kind, &entry.props)));
                cmd::convert_block(&doc, &selection, entry.kind, &entry.props)
            }
            BlockAction::Duplicate => {
                said = Some("Duplicated".to_owned());
                cmd::duplicate_blocks(&doc, &selection, self.store.ids())
            }
            BlockAction::MoveUp => {
                said = Some("Moved up".to_owned());
                cmd::move_up(&doc, &selection)
            }
            BlockAction::MoveDown => {
                said = Some("Moved down".to_owned());
                cmd::move_down(&doc, &selection)
            }
            BlockAction::Delete => {
                said = Some("Deleted".to_owned());
                cmd::delete_selection(&doc, &selection)
            }
            // Changes nothing in the document; the view writes the link.
            BlockAction::CopyLink | BlockAction::CopySynced => None,
            BlockAction::Share | BlockAction::Unsync => None,
            BlockAction::Language | BlockAction::Icon => None,
            BlockAction::Custom(_) | BlockAction::HeaderRow | BlockAction::HeaderColumn => None,
            BlockAction::Tune(..) => {
                let Some(block) = doc.get(menu.block) else { return false };
                let tune = crate::block_tunes::app_tune_value(doc.registry(), block, action);
                let Some((tune, value)) = tune else { return false };
                cmd::set_tune(&doc, &selection, &tune, value)
            }
            BlockAction::Background(_) | BlockAction::Align(_) => {
                let Some((tune, value)) = crate::block_tunes::tune_value(action) else {
                    return false;
                };
                cmd::set_tune(&doc, &selection, tune, value)
            }
        };
        let done = self.run(tx, cx);
        if let Some(said) = said.filter(|_| done) {
            self.announce(said);
        }
        done
    }
}
