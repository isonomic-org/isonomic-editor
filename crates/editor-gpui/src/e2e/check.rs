// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Finding targets in the last frame, and checking what a person sees.

use editor_model::{BlockId, Position, Selection};
use ui::{App, Entity, Pixels, Point, point, px};

use super::play::Memory;
use super::script::{Check, TablePart, Target};
use crate::EditorView;

/// The block at an index of the document order.
fn block(view: &EditorView, ix: usize, cx: &App) -> Option<BlockId> {
    view.state().read(cx).snapshot().flat().get(ix).copied()
}

/// The point a target names, in window coordinates.
pub(crate) fn point_of(view: &EditorView, target: &Target, cx: &App) -> Option<Point<Pixels>> {
    let text_at = |ix: usize, offset: usize| {
        let id = block(view, ix, cx)?;
        let caret = view.caret_point(Position::new(id, offset))?;
        Some(caret + point(px(1.), px(6.)))
    };
    match target {
        Target::Text { block, offset } => text_at(*block, *offset),
        Target::End(ix) => {
            let id = block(view, *ix, cx)?;
            let len = view.state().read(cx).snapshot().get(id)?.content.text().len();
            text_at(*ix, len)
        }
        Target::Handle(ix) => {
            let row = view.row_bounds(block(view, *ix, cx)?)?;
            Some(row.origin + point(px(8.), px(8.)))
        }
        Target::Before(ix, dx) => {
            let leaf = view.leaf_bounds(block(view, *ix, cx)?)?;
            Some(point(leaf.origin.x - px(*dx), leaf.origin.y + px(8.)))
        }
        Target::InRow(ix, down) => {
            let leaf = view.leaf_bounds(block(view, *ix, cx)?)?;
            Some(point(leaf.origin.x + px(4.), leaf.origin.y + leaf.size.height * *down))
        }
        Target::InsertMenu => Some(view.menu_bounds()?.center()),
        Target::ToolbarFirst => {
            let bar = view.format_toolbar_bounds()?;
            Some(bar.origin + point(px(10.), bar.size.height / 2.))
        }
        Target::BlockMenuLast => {
            let menu = view.block_menu_bounds()?;
            Some(point(menu.center().x, menu.origin.y + menu.size.height - px(18.)))
        }
        Target::Replace(button) => Some(view.replace_button_bounds(*button)?.center()),
        Target::Palette => Some(view.color_palette_bounds()?.center()),
        Target::ContentsEntry(ix) => {
            Some(view.contents_entry_bounds(block(view, *ix, cx)?)?.center())
        }
        Target::LanguageButton(ix) => {
            Some(view.language_button_bounds(block(view, *ix, cx)?)?.center())
        }
        Target::LanguageChoice(ix) => Some(view.language_choice_bounds(*ix)?.center()),
        Target::Row(ix) => {
            let (row, start) = view.row_start(block(view, *ix, cx)?)?;
            Some(point(start + px(8.), row.center().y))
        }
        Target::Point(x, y) => Some(point(px(*x), px(*y))),
        Target::Cell(ix, r, c) => point_of(view, &Target::CellAt(*ix, *r, *c, 0.5, 0.5), cx),
        Target::CellAt(ix, r, c, across, down) => {
            let id = block(view, *ix, cx)?;
            let doc = view.state().read(cx).snapshot();
            let table = doc.get(id)?.content.table()?;
            let row = *table.rows().get(*r)?;
            let cell = editor_model::CellKey::new(row, table.columns().get(*c)?.id);
            let bounds = view.cell_bounds(id, cell)?;
            let size = bounds.size;
            Some(bounds.origin + point(size.width * *across, size.height * *down))
        }
        Target::Table(ix, part) => {
            let id = block(view, *ix, cx)?;
            let doc = view.state().read(cx).snapshot();
            let table = doc.get(id)?.content.table()?;
            let piece = match part {
                TablePart::RowGrip(r) => crate::TableChrome::RowGrip(*table.rows().get(*r)?),
                TablePart::ColumnGrip(c) => {
                    crate::TableChrome::ColumnGrip(table.columns().get(*c)?.id)
                }
                TablePart::AddRow => crate::TableChrome::AddRow,
                TablePart::AddColumn => crate::TableChrome::AddColumn,
                TablePart::Border(c) => crate::TableChrome::Border(table.columns().get(*c)?.id),
            };
            Some(view.table_chrome_bounds(id, piece)?.center())
        }
    }
}

fn markdown_of(editor: &Entity<EditorView>, cx: &App) -> String {
    editor.read(cx).state().read(cx).markdown()
}

fn same<T: PartialEq + std::fmt::Debug>(what: &str, actual: T, expected: T) -> Result<(), String> {
    if actual == expected {
        Ok(())
    } else {
        Err(format!("{what}: expected {expected:?}, got {actual:?}"))
    }
}

/// Checks one thing about the editors.
pub(crate) fn check(
    expected: &Check,
    editors: &[Entity<EditorView>],
    focus: usize,
    memory: &Memory,
    cx: &App,
) -> Result<(), String> {
    let editor = &editors[focus];
    let view = editor.read(cx);
    let state = view.state().read(cx);
    let doc = state.snapshot();
    let flat = doc.flat();
    let index_of = |id: BlockId| flat.iter().position(|b| *b == id);
    match expected {
        Check::Markdown(markdown) => same("markdown", state.markdown(), markdown.clone()),
        Check::MarkdownOf(ix, markdown) => {
            let editor = editors.get(*ix).ok_or("no such editor")?;
            same("markdown", markdown_of(editor, cx), markdown.clone())
        }
        Check::Converged => {
            let [a, b] = editors else { return Err("needs two editors".to_owned()) };
            same("the second editor", markdown_of(b, cx), markdown_of(a, cx))
        }
        Check::Caret(ix, offset) => {
            let id = *flat.get(*ix).ok_or("no such block")?;
            same("selection", state.selection().clone(), Selection::caret(id, *offset))
        }
        Check::Selected(text) => {
            let copied = state.copy().unwrap_or_default();
            same("selected text", copied.trim_end_matches('\n').to_owned(), text.clone())
        }
        Check::BlocksSelected(expected) => match state.selection() {
            Selection::Blocks(ids) => {
                let got: Vec<_> = ids.iter().map(|id| index_of(*id)).collect();
                let want: Vec<_> = expected.iter().map(|ix| Some(*ix)).collect();
                same("blocks selected", got, want)
            }
            other => Err(format!("expected blocks selected, got {other:?}")),
        },
        Check::Kind(ix, kind) => {
            let id = *flat.get(*ix).ok_or("no such block")?;
            let block = doc.get(id).ok_or("no such block")?;
            same("block type", block.kind.as_str(), kind)
        }
        Check::Text(ix, text) => {
            let id = *flat.get(*ix).ok_or("no such block")?;
            let block = doc.get(id).ok_or("no such block")?;
            same("text", block.content.text(), text.as_str())
        }
        Check::Blocks(count) => same("blocks", flat.len(), *count),
        Check::SameIds => same("block IDs", flat.as_slice(), memory.ids.as_slice()),
        Check::Changed(expected) => {
            let changed: Vec<_> = memory
                .revs
                .iter()
                .filter(|(id, rev)| doc.contains(*id) && doc.rev(*id) != *rev)
                .filter_map(|(id, _)| index_of(*id))
                .collect();
            same("blocks changed", changed, expected.clone())
        }
        Check::NoReusedIds => {
            let reused: Vec<_> = flat
                .iter()
                .filter(|id| !memory.ids.contains(id) && memory.seen_before.contains(id))
                .collect();
            if reused.is_empty() { Ok(()) } else { Err(format!("IDs used again: {reused:?}")) }
        }
        Check::InsertMenuOpen(open) => {
            same("insert menu open", state.insert_menu().is_some(), *open)
        }
        Check::BlockMenuOpen(open) => same("block menu open", state.block_menu().is_some(), *open),
        Check::ToolbarShown(shown) => {
            same("toolbar shown", view.format_toolbar_bounds().is_some(), *shown)
        }
        Check::Clipboard(text) => {
            let item = cx.read_from_clipboard().and_then(|item| item.text());
            same("clipboard", item.unwrap_or_default(), text.clone())
        }
        Check::Found(count) => {
            same("matches", state.found().map(|found| found.matches().len()), Some(*count))
        }
        Check::Custom(what, probe) => probe((view, cx)).map_err(|error| format!("{what}: {error}")),
    }
}
