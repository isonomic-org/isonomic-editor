// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Drawing a table (B38). Each table row is a row of the index, and
//! each cell a text leaf of its own, so the caret, the selection, marks
//! and links are drawn in a cell as in a paragraph. A row whose cells
//! are not read yet is drawn as a skeleton and read before the next
//! frame; a held-back cell is drawn muted and takes no caret.

use editor_model::{
    Align, Block, BlockId, CellKey, Column, InlineText, RowId, Selection, Table,
    is_grapheme_boundary, prev_grapheme,
};
use ui::base::text::editor_host::{FlowPosition, ParagraphAlign};
use ui::component::ActiveTheme as _;
use ui::prelude::FluentBuilder as _;
use ui::{
    AnyElement, App, Context, FontWeight, InteractiveElement as _, IntoElement as _, MouseButton,
    ParentElement as _, Styled as _, Window, canvas, div, px,
};

use crate::block_handle::{GUTTER_REMS, handle};
use crate::cell_heights::Built;
use crate::flat::{Flat, drawn_table};
use crate::projection::CellLook;
use crate::rows::{INDENT_REMS, Rows};
use crate::state::EditorState;
use crate::table_chrome::BAR_REMS;
use crate::table_scroll::wheel;

/// Whether a switch of the table, such as its header row, is on.
fn switch(block: &Block, name: &str) -> bool {
    block.props.get(name).and_then(editor_model::PropValue::as_bool).unwrap_or(false)
}

/// How a column's cells sit in its width.
fn align_of(column: &Column) -> Option<ParagraphAlign> {
    match column.align? {
        Align::Center => Some(ParagraphAlign::Center),
        Align::Right => Some(ParagraphAlign::End),
        _ => None,
    }
}

impl Rows {
    /// The row of the index at `ix`, one row of a table, or the one row
    /// of a table with no rows or no columns.
    pub(crate) fn table_row(
        &self,
        ix: usize,
        flat: Flat,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let id = flat.block;
        let (Some(block), Some(table)) = (self.doc.get(id), drawn_table(&self.doc, id)) else {
            return div().into_any_element();
        };
        let key = self.keys.borrow_mut().of(id);
        self.drawn.borrow_mut().insert((ix, 0), (key, id));
        // Space is kept right of the table and under its last row for
        // the bars that add a column and a row.
        let chrome = {
            let state = self.state.read(cx);
            state.preset().has_block_menu() && !state.is_read_only()
        };
        let bar = if chrome { window.rem_size() * BAR_REMS } else { px(0.) };
        let mut body = match flat.row.filter(|_| !table.columns().is_empty()) {
            Some(row) => {
                // The row's width until a frame has measured it.
                let depth = self.doc.depth(id).saturating_sub(1) as f32;
                let left = window.rem_size() * (INDENT_REMS * depth + GUTTER_REMS) + bar;
                let guess = f32::from(window.viewport_size().width - left).max(0.);
                let cells = self.table_cells(block, table, row, guess, window, cx);
                let last = table.rows().last() == Some(&row);
                let outer = div().w_full().pr(bar).child(cells);
                outer.when(last, |this| this.pb(bar)).into_any_element()
            }
            None => self.empty_table(id, key, cx),
        };
        let first = flat.row.is_none() || table.rows().first() == flat.row.as_ref();
        if first && table.flag().is_some() {
            // A table past a limit says so over its first row (B35).
            let theme = cx.theme();
            let note = div().text_xs().text_color(theme.muted_foreground).child(TABLE_FLAGGED);
            body = div().flex().flex_col().child(note).child(body).into_any_element();
        }
        // The table's handle sits beside its first row (B39).
        let grip = match first && self.state.read(cx).preset().has_block_menu() {
            true => {
                let shown = self.menu_for == Some(id);
                handle(id, key, shown, &self.state, &self.focus, window, cx)
            }
            false => div().into_any_element(),
        };
        let depth = self.doc.depth(id).saturating_sub(1);
        let indent = window.rem_size() * INDENT_REMS * depth as f32;
        self.finish(block, body, grip, indent, window, cx)
    }

    /// One table row: a cell per column in view, side by side, in a
    /// strip that scrolls sideways with the table's other rows (B38).
    fn table_cells(
        &self,
        block: &Block,
        table: &Table,
        row: RowId,
        guess: f32,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let id = block.id;
        let at = table.row_index(row).unwrap_or(0);
        let header_row = at == 0 && switch(block, editor_blocks::table::HEADER_ROW);
        let header_column = switch(block, editor_blocks::table::HEADER_COLUMN);
        let pending = self.state.read(cx).store().row_pending(id, row);
        if pending {
            // Read before the next frame, which this asks for.
            self.missed.borrow_mut().push((id, row));
            window.refresh();
        }
        let rem = window.rem_size();
        let (laid, (offset, viewport)) = {
            let mut tables = self.tables.borrow_mut();
            let laid = tables.columns(id, table, guess, f32::from(rem));
            (laid, tables.view_of(id, guess))
        };
        let shown = laid.window(offset, viewport);
        self.tables.borrow_mut().counts.frame_rows += 1;
        // A cell built earlier that is taller than the rest keeps the
        // row tall after it scrolls out of view.
        let tallest = self.tables.borrow().heights.tallest((id, row), |column| {
            let ix = table.column_index(column)?;
            Some((table.revision(CellKey::new(row, column)), laid.width(ix)))
        });
        let tallest = px(tallest).max(window.line_height());
        let mut line = div().flex().flex_row().flex_none().relative().left(px(-offset));
        line = line.w(px(laid.total())).child(div().flex_none().w(px(laid.start(shown.start))));
        let columns = &table.columns()[shown.clone()];
        for (place, column) in shown.clone().zip(columns) {
            let cell = CellKey::new(row, column.id);
            let leaf = self.keys.borrow_mut().of_cell(id, cell);
            let width = laid.width(place);
            let theme = cx.theme();
            let mut out = div()
                .id(("table-cell", leaf as usize))
                .flex_none()
                .w(px(width))
                .px_2()
                .py_1()
                .border_color(theme.table_row_border)
                .border_b_1()
                .border_r_1();
            if at == 0 {
                out = out.border_t_1();
            }
            if place == 0 {
                out = out.border_l_1();
            }
            if header_row || (header_column && place == 0) {
                let head = out.bg(theme.table_head).text_color(theme.table_head_foreground);
                out = head.font_weight(FontWeight::SEMIBOLD);
            }
            if self.painted.selected(id, cell) {
                out = out.bg(theme.selection);
            }
            let held = table.held_back(cell);
            let content = match (pending, held) {
                // A row not read yet, and a held-back cell, show a muted
                // bar where text would be, and no leaf.
                (true, _) | (_, true) => {
                    let bar = div().h(window.line_height()).w_full().rounded(theme.radius);
                    bar.bg(theme.muted).into_any_element()
                }
                _ => {
                    let revision = table.revision(cell);
                    let built = Built { table: id, row, column: column.id, revision, width, leaf };
                    self.tables.borrow_mut().heights.built(built);
                    self.cell_leaf((id, cell), table.cell(cell), leaf, align_of(column), window, cx)
                }
            };
            self.tables.borrow_mut().counts.built_one();
            let (state, focus, frame) =
                (self.state.clone(), self.focus.clone(), self.frame.clone());
            out = out.on_mouse_down(MouseButton::Left, move |event, window, cx| {
                cx.stop_propagation();
                window.focus(&focus, cx);
                let index =
                    frame.borrow().leaves.get(&leaf).map(|g| g.index_for_position(event.position));
                let (shift, clicks) = (event.modifiers.shift, event.click_count);
                let press = state
                    .update(cx, |state, cx| state.press_cell((id, cell), index, shift, clicks, cx));
                let mut frame = frame.borrow_mut();
                frame.cell_press = press;
                frame.pressed_at = Some(event.position);
                window.refresh();
            });
            let role = crate::table_roles::cell_role(header_row, header_column && place == 0);
            let text = table.cell(cell).map(InlineText::text);
            let name = crate::table_roles::cell_name(text, !pending && !held);
            let out = out.child(div().min_h(tallest).child(content));
            line = line.child(crate::table_roles::cell(out, role, place, name));
        }
        let key = self.keys.borrow_mut().of(id);
        let size = (table.rows().len(), table.columns().len());
        let line = crate::table_roles::row(line, key, (row, at), size);
        let tables = self.tables.clone();
        let note = canvas(
            move |bounds, window, _| tables.borrow_mut().note((id, row), bounds, viewport, window),
            |_, _, _, _| {},
        );
        let tables = self.tables.clone();
        div()
            .relative()
            .w_full()
            .overflow_hidden()
            .child(note.absolute().top_0().left_0().size_full())
            .child(line)
            .on_scroll(move |event, window, cx| wheel(&tables, id, event, window, cx))
            .into_any_element()
    }

    /// A cell's text as a leaf, its node kept from earlier frames.
    fn cell_leaf(
        &self,
        at: (BlockId, CellKey),
        text: Option<&InlineText>,
        key: u64,
        align: Option<ParagraphAlign>,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let look = CellLook { key, highlight: self.highlight, align };
        let node = {
            let media = self.custom.media.borrow();
            self.projection.borrow_mut().cell(&self.doc, at, text, look, &media.labels)
        };
        let mut rcx = self.render_context(cx);
        let colors = text.map(|text| crate::colors::color_ranges(text, cx)).unwrap_or_default();
        if !colors.is_empty() {
            rcx = rcx.with_foreground_ranges(key, colors);
        }
        let flow = FlowPosition::at(&[&node], 0, true);
        node.render_with_id(("editor-cell", key as usize), flow, &rcx, window, cx)
    }

    /// The one row of a table with no rows or no columns: a press gives
    /// it a row and a column, with the caret in the cell (B38).
    fn empty_table(&self, id: BlockId, key: u64, cx: &mut App) -> AnyElement {
        let theme = cx.theme();
        let (state, focus) = (self.state.clone(), self.focus.clone());
        div()
            .id(("empty-table", key as usize))
            .px_2()
            .py_1()
            .rounded(theme.radius)
            .border_1()
            .border_color(theme.table_row_border)
            .text_color(theme.muted_foreground)
            .child(EMPTY_TABLE)
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                cx.stop_propagation();
                window.focus(&focus, cx);
                state.update(cx, |state, cx| state.fill_empty_table(id, cx));
            })
            .into_any_element()
    }
}

/// What a table past a limit says over its first row: rows, columns or
/// cells another replica holds are not all shown here, or it takes no
/// further cell (B35).
pub const TABLE_FLAGGED: &str = "Past a limit: some of this table may not show or take edits";

/// What the row of a table with no rows or no columns says.
pub const EMPTY_TABLE: &str = "Empty table: click to add a cell";

impl EditorState {
    /// A press in a cell: the caret at `index` of its text, as the
    /// cell's leaf found it, or at its end. A held-back cell takes no
    /// caret, and is selected whole instead.
    pub(crate) fn click_cell(
        &mut self,
        table: BlockId,
        cell: CellKey,
        index: Option<usize>,
        cx: &mut Context<Self>,
    ) {
        let doc = self.snapshot();
        let Some(found) = drawn_table(&doc, table).filter(|found| found.has_cell(cell)) else {
            return;
        };
        if found.held_back(cell) {
            return self.select(Selection::cell(table, cell), cx);
        }
        let text = found.cell(cell).map_or("", InlineText::text);
        let mut offset = index.unwrap_or(text.len()).min(text.len());
        while !text.is_char_boundary(offset) {
            offset -= 1;
        }
        if !is_grapheme_boundary(text, offset) {
            offset = prev_grapheme(text, offset);
        }
        self.select(Selection::cell_caret(table, cell, offset), cx);
    }

    /// Gives a table with no rows or no columns the first of what it
    /// lacks, in one step, and puts the caret in its first cell.
    pub(crate) fn fill_empty_table(&mut self, table: BlockId, cx: &mut Context<Self>) {
        let doc = self.snapshot();
        let Some(found) = editor_commands::table_of(&doc, table) else { return };
        let mut tx = editor_model::Transaction::new(editor_model::Intent::Command);
        let row = match found.rows().first() {
            Some(row) => *row,
            None => {
                let row = editor_model::IdSource::next_row(self.store.ids());
                tx = tx.op(editor_model::Op::InsertRow { table, index: 0, row });
                row
            }
        };
        let column = match found.columns().first() {
            Some(column) => column.id,
            None => {
                let column = editor_model::IdSource::next_column(self.store.ids());
                let op =
                    editor_model::Op::InsertColumn { table, index: 0, column: Column::new(column) };
                tx = tx.op(op);
                column
            }
        };
        let tx = tx.select(Selection::cell_caret(table, CellKey::new(row, column), 0));
        self.run(Some(tx), cx);
    }
}
