// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A table's grips and add bars (B39). A row grip sits at the left edge
//! of a row and a column grip over the top edge of a column, or of the
//! viewport when the table's top has scrolled out; each shows for the
//! row and column under the pointer and for those of the head's cell. A
//! press on one selects its row or column, with Shift from the selected
//! ones; letting go opens the row or column menu. A bar under the last
//! row adds a row, and one right of the last column adds a column; they
//! show while the pointer is over the table. Read-only, compact and
//! preview editors show none of them.

use std::collections::BTreeMap;

use editor_model::{BlockId, CellKey, ColumnId, PropValue, RowId, Selection};
use ui::base::PressableExt as _;
use ui::component::{ActiveTheme as _, Icon, IconName, PressTintExt as _, Sizable as _};
use ui::{
    AnyElement, App, Bounds, Context, DispatchPhase, InteractiveElement as _, IntoElement as _,
    MouseButton, MouseDownEvent, ParentElement as _, Pixels, Point, Styled as _, Window, canvas,
    div, point, px, size,
};

use crate::flat::drawn_table;
use crate::floating::Floating;
use crate::state::EditorState;
use crate::table_menu::{TableLines, selected_anchor, whole_lines};
use crate::table_scroll::{Drawn, SharedTables};
use crate::view::EditorView;

/// A grip's short side and its long one, in rems.
const GRIP_SHORT_REMS: f32 = 0.5;
const GRIP_LONG_REMS: f32 = 1.25;
/// How thick an add bar is, in rems: the space kept for it right of a
/// table and under its last row.
pub(crate) const BAR_REMS: f32 = 0.75;

/// What of a table the pointer is over: the table, and its row and
/// column there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Hover {
    pub table: BlockId,
    pub row: Option<RowId>,
    pub column: Option<ColumnId>,
}

/// A piece of a table's chrome, for finding where it is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableChrome {
    RowGrip(RowId),
    ColumnGrip(ColumnId),
    AddRow,
    AddColumn,
    /// The border right of a column, while the pointer is over the
    /// table.
    Border(ColumnId),
}

/// Where `piece` of a table drawn as `drawn` goes, in window
/// coordinates; `top` is the top of the editor's viewport.
pub(crate) fn place(
    drawn: &Drawn,
    piece: TableChrome,
    top: Pixels,
    rem: Pixels,
) -> Option<Bounds<Pixels>> {
    let (short, long, bar) = (rem * GRIP_SHORT_REMS, rem * GRIP_LONG_REMS, rem * BAR_REMS);
    let area = drawn.bounds;
    let column_x = |ix: usize| area.origin.x + px(drawn.columns.start(ix) - drawn.offset);
    let end_x = (column_x(drawn.columns.len())).min(area.right());
    match piece {
        TableChrome::RowGrip(row) => {
            let (_, at) = drawn.rows.iter().find(|(id, _)| *id == row)?;
            let y = at.origin.y + (at.size.height - long).max(px(0.)) / 2.;
            Some(Bounds::new(point(at.origin.x, y), size(short, long.min(at.size.height))))
        }
        TableChrome::ColumnGrip(column) => {
            let ix = drawn.column_ids.iter().position(|id| *id == column)?;
            let middle = column_x(ix) + px(drawn.columns.width(ix)) / 2.;
            if middle < area.left() || middle > area.right() {
                return None;
            }
            let y = area.origin.y.max(top) - short / 2.;
            Some(Bounds::new(point(middle - long / 2., y), size(long, short)))
        }
        TableChrome::AddRow => {
            let (row, at) = drawn.rows.last()?;
            (drawn.last_row == Some(*row)).then_some(())?;
            Some(Bounds::new(point(area.origin.x, at.bottom()), size(end_x - area.left(), bar)))
        }
        TableChrome::Border(column) => {
            let ix = drawn.column_ids.iter().position(|id| *id == column)?;
            let x = column_x(ix) + px(drawn.columns.width(ix));
            if x < area.left() || x > area.right() + px(0.5) {
                return None;
            }
            let width = crate::table_drag::border_width(rem);
            Some(Bounds::new(point(x - width / 2., area.top()), size(width, area.size.height)))
        }
        TableChrome::AddColumn => {
            let x = column_x(drawn.columns.len());
            (x <= area.right() + px(0.5)).then_some(())?;
            Some(Bounds::new(point(x, area.origin.y), size(bar, area.size.height)))
        }
    }
}

/// What of a table drawn as `drawn` is at `at`: the area kept for its
/// grips and bars counts as the table's.
pub(crate) fn hover_at(
    table: BlockId,
    drawn: &Drawn,
    at: Point<Pixels>,
    rem: Pixels,
) -> Option<Hover> {
    let margin = rem * GRIP_LONG_REMS;
    let area = drawn.bounds.dilate(margin);
    if !area.contains(&at) {
        return None;
    }
    let row = drawn
        .rows
        .iter()
        .find(|(_, row)| at.y < row.bottom())
        .or(drawn.rows.last())
        .map(|(id, _)| *id);
    let x = f32::from(at.x - drawn.bounds.origin.x) + drawn.offset;
    let ix =
        (0..drawn.columns.len()).find(|ix| x < drawn.columns.start(*ix) + drawn.columns.width(*ix));
    let column = ix.or(drawn.columns.len().checked_sub(1)).and_then(|ix| drawn.column_ids.get(ix));
    Some(Hover { table, row, column: column.copied() })
}

impl EditorView {
    /// Whether this editor shows grips, bars and table menus.
    pub(crate) fn shows_table_chrome(&self, cx: &App) -> bool {
        let state = self.state.read(cx);
        state.preset().has_block_menu() && !state.is_read_only()
    }

    /// The pointer moved: what table, row and column it is over.
    pub(crate) fn table_hover(
        &mut self,
        at: Point<Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let rem = window.rem_size();
        let shown = self.shows_table_chrome(cx);
        let now = shown.then(|| {
            let tables = self.tables.borrow();
            let ids = tables.drawn_now();
            ids.into_iter().find_map(|id| hover_at(id, &tables.drawn(id)?, at, rem))
        });
        let now = now.flatten();
        let mut tables = self.tables.borrow_mut();
        if tables.hover != now {
            tables.hover = now;
            cx.notify();
        }
    }

    /// Where a piece of a table's chrome was drawn in the last frame,
    /// if it was. For tests.
    #[doc(hidden)]
    pub fn table_chrome_bounds(
        &self,
        table: BlockId,
        piece: TableChrome,
    ) -> Option<Bounds<Pixels>> {
        let tables = self.tables.borrow();
        let drawn = tables.drawn(table)?;
        let shown = tables.chrome_drawn.contains(&(table, piece));
        let top = self.list.viewport_bounds().origin.y;
        place(&drawn, piece, top, tables.rem).filter(|_| shown)
    }

    /// The grips and bars of the tables in view.
    pub(crate) fn render_table_chrome(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        self.tables.borrow_mut().chrome_drawn.clear();
        if !self.shows_table_chrome(cx) {
            return Vec::new();
        }
        let state = self.state.read(cx);
        let doc = state.snapshot();
        let head = match state.selection() {
            Selection::CellText { table, cell, .. } => Some((*table, *cell)),
            Selection::Cells { table, rows, columns } => {
                rows.last().zip(columns.last()).map(|(r, c)| (*table, CellKey::new(*r, *c)))
            }
            _ => None,
        };
        let hover = self.tables.borrow().hover;
        // Any press forgets the grip pressed before; a press on a grip
        // then notes itself.
        let tables = self.tables.clone();
        let forget = canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                let tables = tables.clone();
                window.on_mouse_event(move |_: &MouseDownEvent, phase, _, _| {
                    if phase == DispatchPhase::Capture {
                        tables.borrow_mut().pressed = None;
                    }
                });
            },
        );
        let mut out = vec![forget.absolute().size_0().into_any_element()];
        let drawn = self.tables.borrow().drawn_last();
        for table in drawn {
            if drawn_table(&doc, table).is_none() {
                continue;
            }
            let hovered = hover.filter(|hover| hover.table == table);
            let caret = head.filter(|(id, _)| *id == table).map(|(_, cell)| cell);
            let mut pieces = Vec::new();
            for row in
                [hovered.and_then(|h| h.row), caret.map(|cell| cell.row)].into_iter().flatten()
            {
                pieces.push(TableChrome::RowGrip(row));
            }
            for column in
                [hovered.and_then(|h| h.column), caret.map(|c| c.column)].into_iter().flatten()
            {
                pieces.push(TableChrome::ColumnGrip(column));
            }
            if hovered.is_some() {
                pieces.extend([TableChrome::AddRow, TableChrome::AddColumn]);
            }
            pieces.dedup();
            for piece in pieces {
                if self.tables.borrow().chrome_drawn.contains(&(table, piece)) {
                    continue;
                }
                self.tables.borrow_mut().chrome_drawn.push((table, piece));
                out.push(self.chrome_piece(table, piece, cx));
            }
        }
        out
    }

    fn chrome_piece(
        &self,
        table: BlockId,
        piece: TableChrome,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let view = cx.entity();
        let theme = cx.theme();
        let (state, focus) = (self.state.clone(), self.focus.clone());
        let pressed = self.tables.clone();
        let key = self.keys.borrow().get(table).unwrap_or(0);
        let (name, number, icon) = match piece {
            TableChrome::RowGrip(row) => {
                ("table-row-grip", row.0 as u64, IconName::EllipsisVertical)
            }
            TableChrome::ColumnGrip(column) => {
                ("table-column-grip", column.0 as u64, IconName::Ellipsis)
            }
            TableChrome::AddRow => ("table-add-row", key, IconName::Plus),
            TableChrome::AddColumn => ("table-add-column", key, IconName::Plus),
            TableChrome::Border(_) => return div().into_any_element(),
        };
        let element = div()
            .id((name, number))
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .rounded(theme.radius)
            .bg(theme.muted)
            .text_color(theme.muted_foreground)
            .pressable(true)
            .press_tint(cx)
            .child(Icon::new(icon).xsmall())
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                cx.stop_propagation();
                window.focus(&focus, cx);
                let (shift, at) = (event.modifiers.shift, event.position);
                pressed.borrow_mut().pressed = Some((table, piece));
                state.update(cx, |state, cx| state.press_table_chrome(table, piece, shift, cx));
                view.update(cx, |view, cx| view.pick_up_lines(table, piece, at, cx));
            });
        let (state, tables) = (self.state.clone(), self.tables.clone());
        let element = element.on_mouse_up(MouseButton::Left, move |event, _, cx| {
            // Only a press that began on this grip, and did not move into
            // a drag (which lands on its own), opens its menu.
            let began_here = tables.borrow_mut().pressed.take() == Some((table, piece));
            if EditorView::let_go_unmoved(&tables) && began_here {
                let at = event.position;
                state.update(cx, |state, cx| state.release_table_chrome(table, piece, at, cx));
            }
        });
        let (tables, list) = (self.tables.clone(), self.list.clone());
        let place = place_of(tables, list, table, piece);
        Floating::new(element.into_any_element(), place).into_any_element()
    }
}

/// Where a piece goes once its table's rows are laid out this frame.
fn place_of(
    tables: SharedTables,
    list: ui::ListState,
    table: BlockId,
    piece: TableChrome,
) -> crate::floating::Place {
    Box::new(move || {
        let drawn = tables.borrow().drawn(table)?;
        let rem = tables.borrow().rem;
        place(&drawn, piece, list.viewport_bounds().origin.y, rem)
    })
}

/// The argument map of an add bar's command: one line after the last.
fn after(last: u128) -> PropValue {
    let mut map = BTreeMap::new();
    map.insert("side".to_owned(), PropValue::Text("after".to_owned()));
    map.insert("at".to_owned(), PropValue::Text(format!("{last:032x}")));
    PropValue::Map(map)
}

impl EditorState {
    /// A press on a grip selects its row or column, with Shift from the
    /// rows or columns selected; a press on an add bar adds a line.
    pub(crate) fn press_table_chrome(
        &mut self,
        table: BlockId,
        piece: TableChrome,
        shift: bool,
        cx: &mut Context<Self>,
    ) {
        let doc = self.snapshot();
        let Some(found) = drawn_table(&doc, table) else { return };
        self.close_menu(cx);
        self.close_block_menu(cx);
        let (lines, id) = match piece {
            TableChrome::RowGrip(row) => (TableLines::Rows, row.0),
            TableChrome::ColumnGrip(column) => (TableLines::Columns, column.0),
            TableChrome::AddRow => {
                let Some(last) = found.rows().last() else { return };
                self.run_command("table_insert_rows", &after(last.0), Some(table), cx);
                return;
            }
            TableChrome::AddColumn => {
                let Some(last) = found.columns().last() else { return };
                self.run_command("table_insert_columns", &after(last.id.0), Some(table), cx);
                return;
            }
            TableChrome::Border(_) => return,
        };
        let anchor = selected_anchor(self.selection(), found, table, lines).filter(|_| shift);
        if let Some(selection) = whole_lines(found, table, lines, anchor.unwrap_or(id), id) {
            self.select(selection, cx);
        }
    }

    /// Letting go of a grip opens the menu of the selected rows or
    /// columns where it was let go.
    pub(crate) fn release_table_chrome(
        &mut self,
        table: BlockId,
        piece: TableChrome,
        at: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let lines = match piece {
            TableChrome::RowGrip(_) => TableLines::Rows,
            TableChrome::ColumnGrip(_) => TableLines::Columns,
            _ => return,
        };
        self.open_table_menu(table, lines, at, cx);
    }
}
