// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Dragging a table's rows, columns and column borders (B39). A press
//! on a grip that moves a quarter of a rem drags the selected rows or
//! columns: a line shows where they would land, the view scrolls at its
//! edges, Escape puts them back, and letting go moves them in one
//! transaction and one undo step, only among the rows or columns of
//! that table. Dragging the border right of a column sets its width,
//! held to 2 to 60 rems, one undo step a drag; a double click on the
//! border clears the width.

use std::collections::BTreeMap;

use editor_model::{BlockId, ColumnId, ColumnSetting, PropValue, Selection};
use ui::component::ActiveTheme as _;
use ui::{
    AnyElement, App, Bounds, Context, CursorStyle, DispatchPhase, InteractiveElement as _,
    IntoElement as _, MouseButton, MouseUpEvent, ParentElement as _, Pixels, Point, Styled as _,
    Window, canvas, div, point, px, size,
};

use crate::flat::drawn_table;
use crate::floating::Floating;
use crate::table_chrome::TableChrome;
use crate::table_menu::TableLines;
use crate::table_scroll::{Drawn, SharedTables};
use crate::view::EditorView;

/// How far the pointer moves, in rems, before a press on a grip drags.
const DRAG_START_REMS: f32 = 0.25;
/// How thick the line that shows where lines would land is, in rems.
const DROP_LINE_REMS: f32 = 0.125;
/// How wide the place that takes a border drag is, in rems.
const BORDER_REMS: f32 = 0.5;
/// The group of a border's place, whose line shows on hover.
const BORDER_GROUP: &str = "table-border";
/// The narrowest and the widest a dragged column gets, in rems (B32).
const LEAST_WIDTH: f64 = 2.;
const MOST_WIDTH: f64 = 60.;
/// How far a drag held past an edge scrolls a frame, in rems.
const EDGE_STEP_REMS: f32 = 1.;

/// A drag on a table: of rows or columns by a grip, or of a border.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum TableDrag {
    Lines {
        table: BlockId,
        lines: TableLines,
        /// The lines that move, in table order, and the others.
        moving: Vec<u128>,
        others: Vec<u128>,
        from: Point<Pixels>,
        at: Point<Pixels>,
        moved: bool,
        /// Where they would land: an index among the others.
        to: Option<usize>,
    },
    Border {
        table: BlockId,
        column: ColumnId,
        from: Pixels,
        /// The column's width when the press came, in pixels.
        start: f32,
        /// The grouped edits of this drag, one undo step.
        key: String,
    },
}

/// The lines of `lines`' kind the selection holds whole, in table order.
fn selected(table: &editor_model::Table, selection: &Selection, lines: TableLines) -> Vec<u128> {
    let Selection::Cells { rows, columns, .. } = selection else { return Vec::new() };
    match lines {
        TableLines::Rows => {
            table.rows().iter().map(|r| r.0).filter(|r| rows.iter().any(|x| x.0 == *r)).collect()
        }
        TableLines::Columns => table
            .columns()
            .iter()
            .map(|c| c.id.0)
            .filter(|c| columns.iter().any(|x| x.0 == *c))
            .collect(),
    }
}

/// Where lines dropped at `to` among `others` would land, as a line.
fn drop_line(drawn: &Drawn, drag: &TableDrag, rem: Pixels) -> Option<Bounds<Pixels>> {
    let TableDrag::Lines { lines, others, to: Some(to), .. } = drag else { return None };
    let thick = rem * DROP_LINE_REMS;
    let area = drawn.bounds;
    match lines {
        TableLines::Rows => {
            // Before the next of the others, or after the one before it
            // when the next is not drawn: the same place, as the drop is.
            let drawn_row = |id: Option<&u128>| {
                let id = id?;
                drawn.rows.iter().find(|(row, _)| row.0 == *id).map(|(_, bounds)| *bounds)
            };
            let before = to.checked_sub(1).and_then(|at| others.get(at));
            let y = match (drawn_row(others.get(*to)), drawn_row(before)) {
                (Some(next), _) => next.top(),
                (None, Some(last)) => last.bottom(),
                (None, None) => return None,
            };
            Some(Bounds::new(point(area.left(), y - thick / 2.), size(area.size.width, thick)))
        }
        TableLines::Columns => {
            let x_of = |ix: usize| area.left() + px(drawn.columns.start(ix) - drawn.offset);
            let x = match others.get(*to) {
                Some(next) => x_of(drawn.column_ids.iter().position(|id| id.0 == *next)?),
                None => x_of(drawn.columns.len()),
            };
            Some(Bounds::new(point(x - thick / 2., area.top()), size(thick, area.size.height)))
        }
    }
}

/// Where lines dragged to `at` would land: before the first of the
/// others whose middle is past the pointer, else after them all.
fn target(drawn: &Drawn, lines: TableLines, others: &[u128], at: Point<Pixels>) -> Option<usize> {
    let shown: Vec<(u128, f32)> = match lines {
        TableLines::Rows => {
            drawn.rows.iter().map(|(id, b)| (id.0, f32::from(b.center().y - at.y))).collect()
        }
        TableLines::Columns => (0..drawn.columns.len())
            .filter_map(|ix| {
                let middle = drawn.columns.start(ix) + drawn.columns.width(ix) / 2. - drawn.offset;
                let x = f32::from(at.x - drawn.bounds.left());
                Some((drawn.column_ids.get(ix)?.0, middle - x))
            })
            .collect(),
    };
    let next = shown.iter().find(|(id, past)| *past > 0. && others.contains(id));
    match next {
        Some((id, _)) => others.iter().position(|other| other == id),
        // Past every line shown: after the last shown of the others.
        None => {
            let last = shown.iter().rev().find(|(id, _)| others.contains(id))?;
            Some(others.iter().position(|other| *other == last.0)? + 1)
        }
    }
}

/// The argument map of a move: the lines and where among the others.
fn move_args(lines: TableLines, moving: &[u128], to: usize) -> PropValue {
    let key = if lines == TableLines::Rows { "rows" } else { "columns" };
    let ids = moving.iter().map(|id| PropValue::Text(format!("{id:032x}"))).collect();
    let mut map = BTreeMap::new();
    map.insert(key.to_owned(), PropValue::List(ids));
    map.insert("to".to_owned(), PropValue::Int(to as i64));
    PropValue::Map(map)
}

impl EditorView {
    /// A press on a grip that has just selected its lines: they are
    /// picked up, to be dragged once the pointer moves far enough.
    pub(crate) fn pick_up_lines(
        &mut self,
        table: BlockId,
        piece: TableChrome,
        at: Point<Pixels>,
        cx: &App,
    ) {
        let lines = match piece {
            TableChrome::RowGrip(_) => TableLines::Rows,
            TableChrome::ColumnGrip(_) => TableLines::Columns,
            _ => return,
        };
        let state = self.state.read(cx);
        let doc = state.snapshot();
        let Some(found) = drawn_table(&doc, table) else { return };
        let moving = selected(found, state.selection(), lines);
        let all: Vec<u128> = match lines {
            TableLines::Rows => found.rows().iter().map(|r| r.0).collect(),
            TableLines::Columns => found.columns().iter().map(|c| c.id.0).collect(),
        };
        let others = all.into_iter().filter(|id| !moving.contains(id)).collect();
        let drag =
            TableDrag::Lines { table, lines, moving, others, from: at, at, moved: false, to: None };
        self.tables.borrow_mut().drag = Some(drag);
    }

    /// Letting go of a grip: whether the press had not moved, which
    /// opens the menu.
    pub(crate) fn let_go_unmoved(tables: &SharedTables) -> bool {
        let mut tables = tables.borrow_mut();
        match tables.drag {
            Some(TableDrag::Lines { moved: false, .. }) => {
                tables.drag = None;
                true
            }
            _ => false,
        }
    }

    /// The pointer moved while a table drag is held; whether one is.
    pub(crate) fn table_drag_move(
        &mut self,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let rem = window.rem_size();
        let Some(drag) = self.tables.borrow().drag.clone() else { return false };
        match drag {
            TableDrag::Lines { table, lines, moving, others, from, moved, .. } => {
                let far = (at.x - from.x).abs().max((at.y - from.y).abs()) >= rem * DRAG_START_REMS;
                let moved = moved || far;
                let drawn = self.tables.borrow().drawn(table);
                let to = drawn.and_then(|d| target(&d, lines, &others, at)).filter(|_| moved);
                self.grabbing = moved;
                let next = TableDrag::Lines { table, lines, moving, others, from, at, moved, to };
                self.tables.borrow_mut().drag = Some(next);
                cx.notify();
            }
            TableDrag::Border { table, column, from, start, key } => {
                let width = ((start + f32::from(at.x - from)) / f32::from(rem)) as f64;
                let width = (width.clamp(LEAST_WIDTH, MOST_WIDTH) * 4.).round() / 4.;
                self.state.update(cx, |state, cx| {
                    state.apply_grouped(
                        table,
                        &key,
                        |command| {
                            let doc = command.document();
                            let current = drawn_table(doc, table)?.column(column)?.width;
                            let set = ColumnSetting::Width(Some(width));
                            let edit = editor_commands::Edit::new().set_column(table, column, set);
                            (current != Some(width)).then_some(edit)
                        },
                        cx,
                    );
                });
            }
        }
        true
    }

    /// Letting go: dragged lines land where the line showed.
    pub(crate) fn table_drag_end(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(drag) = self.tables.borrow_mut().drag.take() else { return };
        self.grabbing = false;
        // A press that hardly moved is a click on the grip: its menu.
        if let TableDrag::Lines { table, lines, moved: false, .. } = drag {
            self.state.update(cx, |state, cx| state.open_table_menu(table, lines, at, cx));
            return;
        }
        if let TableDrag::Lines { table, lines, moving, moved: true, to: Some(to), .. } = drag {
            let name = match lines {
                TableLines::Rows => "table_move_rows",
                TableLines::Columns => "table_move_columns",
            };
            let args = move_args(lines, &moving, to);
            self.state.update(cx, |state, cx| state.run_command(name, &args, Some(table), cx));
        }
        cx.notify();
    }

    /// Escape while lines are dragged puts them back; whether it did.
    pub(crate) fn cancel_table_drag(&mut self, cx: &mut Context<Self>) -> bool {
        let mut tables = self.tables.borrow_mut();
        if !matches!(tables.drag, Some(TableDrag::Lines { moved: true, .. })) {
            return false;
        }
        tables.drag = None;
        self.grabbing = false;
        cx.notify();
        true
    }

    /// Before a frame: dragged rows held past the top or the bottom of
    /// the view scroll it, and columns past the table's sides scroll
    /// the table, a step a frame.
    pub(crate) fn table_drag_edges(&mut self, window: &mut Window) {
        let rem = window.rem_size();
        let Some(TableDrag::Lines { table, lines, at, moved: true, .. }) =
            self.tables.borrow().drag.clone()
        else {
            return;
        };
        let step = rem * EDGE_STEP_REMS;
        let moved = match lines {
            TableLines::Rows => {
                let view = self.list.viewport_bounds();
                let by = if at.y < view.top() {
                    -step
                } else if at.y > view.bottom() {
                    step
                } else {
                    return;
                };
                let before = self.list.logical_scroll_top();
                self.list.scroll_by(by);
                self.list.logical_scroll_top() != before
            }
            TableLines::Columns => {
                let Some(drawn) = self.tables.borrow().drawn(table) else { return };
                let by = if at.x < drawn.bounds.left() {
                    -f32::from(step)
                } else if at.x > drawn.bounds.right() {
                    f32::from(step)
                } else {
                    return;
                };
                let before = drawn.offset;
                let mut tables = self.tables.borrow_mut();
                tables.scroll_by(table, by);
                tables.drawn(table).is_some_and(|now| now.offset != before)
            }
        };
        // The lines now at the edge are where they would land; at the
        // scroll's end nothing moves, and nothing is drawn again.
        let mut tables = self.tables.borrow_mut();
        let drawn = tables.drawn(table);
        if let Some(TableDrag::Lines { others, to, .. }) = tables.drag.as_mut() {
            *to = drawn.and_then(|drawn| target(&drawn, lines, others, at)).or(*to);
        }
        if moved {
            window.refresh();
        }
    }

    /// Where the line that shows where dragged lines would land was
    /// drawn. For tests.
    #[doc(hidden)]
    pub fn table_drop_line(&self) -> Option<Bounds<Pixels>> {
        let tables = self.tables.borrow();
        let drag = tables.drag.as_ref()?;
        let TableDrag::Lines { table, .. } = drag else { return None };
        drop_line(&tables.drawn(*table)?, drag, tables.rem)
    }

    /// The drop line, the places that take a border drag, and while a
    /// drag is held, what hears the pointer let go anywhere.
    pub(crate) fn render_table_drags(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut out = Vec::new();
        // Read-only, compact and preview editors take no table drags.
        if !self.shows_table_chrome(cx) {
            self.tables.borrow_mut().drag = None;
            return out;
        }
        let drag = self.tables.borrow().drag.clone();
        if drag.is_some() {
            let view = cx.entity();
            let listen = canvas(
                |_, _, _| {},
                move |_, _, window, _| {
                    let view = view.clone();
                    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                        if phase == DispatchPhase::Bubble {
                            let at = event.position;
                            view.update(cx, |view, cx| view.table_drag_end(at, cx));
                        }
                    });
                },
            );
            out.push(listen.absolute().size_0().into_any_element());
        }
        if let Some(drag @ TableDrag::Lines { table, moved: true, .. }) = drag {
            let tables = self.tables.clone();
            let line = div().size_full().bg(cx.theme().primary).into_any_element();
            let place = Box::new(move || {
                let tables = tables.borrow();
                drop_line(&tables.drawn(table)?, &drag, tables.rem)
            });
            out.push(Floating::new(line, place).into_any_element());
        }
        out.extend(self.render_borders(cx));
        out
    }

    /// A place to drag over each border of the hovered table's columns
    /// in view, right of each column.
    fn render_borders(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let hover = self.tables.borrow().hover;
        let Some(table) = hover.map(|hover| hover.table) else { return Vec::new() };
        let Some(drawn) = self.tables.borrow().drawn_last_frame(table) else { return Vec::new() };
        let mut out = Vec::new();
        for column in drawn.column_ids.iter().copied() {
            let piece = TableChrome::Border(column);
            let place = crate::table_chrome::place(&drawn, piece, px(0.), self.tables.borrow().rem);
            if place.is_none() {
                continue;
            }
            self.tables.borrow_mut().chrome_drawn.push((table, piece));
            out.push(self.border(table, column, cx));
        }
        out
    }

    fn border(&self, table: BlockId, column: ColumnId, cx: &mut Context<Self>) -> AnyElement {
        let (tables, state, view) = (self.tables.clone(), self.state.clone(), cx.entity());
        let hover = cx.theme().primary;
        // A line as thin as the drop line shows on the border hovered.
        let line = div().h_full().w(self.tables.borrow().rem * DROP_LINE_REMS);
        let line = line.group_hover(BORDER_GROUP, move |style| style.bg(hover));
        let element = div()
            .id(("table-border", column.0 as u64))
            .group(BORDER_GROUP)
            .size_full()
            .flex()
            .justify_center()
            .cursor(CursorStyle::ResizeLeftRight)
            .child(line)
            .on_mouse_down(MouseButton::Left, move |event, _, cx| {
                cx.stop_propagation();
                if event.click_count >= 2 {
                    let mut map = BTreeMap::new();
                    map.insert("column".to_owned(), PropValue::Text(format!("{:032x}", column.0)));
                    map.insert("width".to_owned(), PropValue::Null);
                    let args = PropValue::Map(map);
                    state.update(cx, |s, cx| {
                        s.run_command("table_set_column", &args, Some(table), cx)
                    });
                    return;
                }
                let Some(drawn) = tables.borrow().drawn(table) else { return };
                let Some(ix) = drawn.column_ids.iter().position(|id| *id == column) else { return };
                let mut tables = tables.borrow_mut();
                tables.drags += 1;
                let key = format!("table-column-width-{}", tables.drags);
                let start = drawn.columns.width(ix);
                let from = event.position.x;
                tables.drag = Some(TableDrag::Border { table, column, from, start, key });
                view.update(cx, |_, cx| cx.notify());
            });
        let (tables, list) = (self.tables.clone(), self.list.clone());
        let piece = TableChrome::Border(column);
        let place = Box::new(move || {
            let tables = tables.borrow();
            let top = list.viewport_bounds().origin.y;
            crate::table_chrome::place(&tables.drawn(table)?, piece, top, tables.rem)
        });
        Floating::new(element.into_any_element(), place).into_any_element()
    }
}

/// The width of a border's place, for [`crate::table_chrome::place`].
pub(crate) fn border_width(rem: Pixels) -> Pixels {
    rem * BORDER_REMS
}
