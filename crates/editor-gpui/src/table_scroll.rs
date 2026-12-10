// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Scrolling a wide table sideways (B38). Each table has one sideways
//! offset, shared by its rows. It is the view's, not the document's: it
//! is not saved, synced or undone. It follows a horizontal wheel or
//! swipe over the table, the caret when it moves to a cell out of view,
//! and a scrollbar along the bottom of the part of the table in view.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use editor_model::{BlockId, CellKey, ColumnId, Document, RowId, Selection, Table};
use ui::base::{Scrollbar, ScrollbarHandle};
use ui::{
    AnyElement, App, Bounds, Context, IntoElement as _, ListState, ParentElement as _, Pixels,
    Point, ScrollEvent, Size, Styled as _, Window, canvas, div, point, px, size,
};

use crate::cell_heights::Heights;
use crate::flat::drawn_table;
use crate::table_columns::Columns;
use crate::view::EditorView;

pub(crate) type SharedTables = Rc<RefCell<Tables>>;

/// What the view keeps of its tables between frames: their sideways
/// offsets, the heights their cells were measured at, and counts.
#[derive(Default)]
pub(crate) struct Tables {
    scrolls: HashMap<BlockId, Scroll>,
    /// Each table's columns as laid out for this frame.
    laid: HashMap<BlockId, Rc<Columns>>,
    pub(crate) heights: Heights,
    /// The cell the head was in at the last frame, which the offset
    /// follows when it changes.
    head: Option<(BlockId, CellKey)>,
    pub(crate) counts: TableCounts,
    /// What of a table the pointer is over.
    pub(crate) hover: Option<crate::table_chrome::Hover>,
    /// The grip a press began on, until the next press.
    pub(crate) pressed: Option<(BlockId, crate::table_chrome::TableChrome)>,
    /// The grips and bars the frame drew, by table.
    pub(crate) chrome_drawn: Vec<(BlockId, crate::table_chrome::TableChrome)>,
    /// The size of a rem in the frame being drawn.
    pub(crate) rem: Pixels,
    /// A drag of rows, columns or a border, and how many border drags
    /// there have been, each its own undo step.
    pub(crate) drag: Option<crate::table_drag::TableDrag>,
    pub(crate) drags: usize,
    /// Where each table was drawn in the last frame.
    last_drawn: HashMap<BlockId, Drawn>,
}

/// The work frames have done drawing tables. For tests.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TableCounts {
    /// Cells built, in every frame so far.
    pub built: usize,
    /// Cells built by the last frame.
    pub frame_built: usize,
    /// Table rows built by the last frame.
    pub frame_rows: usize,
    /// Cells whose height was measured, at their revision and width.
    pub measured: usize,
    /// Rows of the index given to the list to measure again, any
    /// block's as well as table rows, in every frame so far: the rows
    /// the list lays out anew. Cells are counted in `measured`.
    pub spliced: usize,
}

impl TableCounts {
    pub(crate) fn built_one(&mut self) {
        self.built += 1;
        self.frame_built += 1;
    }
}

#[derive(Clone, Debug, Default)]
struct Scroll {
    /// How far the table is scrolled sideways, in pixels.
    offset: f32,
    /// How wide the part of a row in view was, as last drawn.
    width: f32,
    /// How wide its columns are together, as last laid out.
    total: f32,
    /// Where its rows were drawn this frame, and in the last one.
    bounds: Option<Bounds<Pixels>>,
    last: Option<Bounds<Pixels>>,
    /// Each row drawn this frame, in the order drawn.
    rows: Vec<(RowId, Bounds<Pixels>)>,
    /// The table's columns and its last row, as laid out.
    column_ids: Rc<[ColumnId]>,
    last_row: Option<RowId>,
}

/// Where a table was drawn: the part of its rows in view, each row, its
/// sideways offset and its columns.
#[derive(Clone)]
pub(crate) struct Drawn {
    pub bounds: Bounds<Pixels>,
    pub rows: Vec<(RowId, Bounds<Pixels>)>,
    pub offset: f32,
    pub columns: Rc<Columns>,
    pub column_ids: Rc<[ColumnId]>,
    pub last_row: Option<RowId>,
}

impl Tables {
    /// Before a frame: measures the cells the last one built, against
    /// where their leaves were drawn, and forgets that frame's layout.
    pub fn begin_frame(
        &mut self,
        leaves: &HashMap<u64, ui::base::text::editor_host::LeafGeometry>,
    ) {
        let measured = self.heights.measure(leaves);
        self.counts.measured += measured;
        self.counts.frame_built = 0;
        self.counts.frame_rows = 0;
        let ids: Vec<BlockId> = self.scrolls.keys().copied().collect();
        self.last_drawn = ids.into_iter().filter_map(|id| Some((id, self.drawn(id)?))).collect();
        self.laid.clear();
        for scroll in self.scrolls.values_mut() {
            scroll.last = scroll.bounds.take();
            scroll.rows.clear();
        }
    }

    /// The columns of `table`, block `id`, laid out for this frame in a
    /// row `guess` pixels wide until a frame has measured the row.
    pub fn columns(&mut self, id: BlockId, table: &Table, guess: f32, rem: f32) -> Rc<Columns> {
        if let Some(laid) = self.laid.get(&id) {
            return laid.clone();
        }
        let scroll = self.scrolls.entry(id).or_default();
        let width = if scroll.width > 0. { scroll.width } else { guess };
        let laid = Rc::new(Columns::new(table.columns(), width, rem));
        scroll.total = laid.total();
        scroll.column_ids = table.columns().iter().map(|column| column.id).collect();
        scroll.last_row = table.rows().last().copied();
        scroll.offset = scroll.offset.clamp(0., laid.max_offset(width));
        self.laid.insert(id, laid.clone());
        laid
    }

    /// The table's sideways offset and the width of its rows in view,
    /// `guess` until a frame has measured them.
    pub fn view_of(&self, id: BlockId, guess: f32) -> (f32, f32) {
        match self.scrolls.get(&id) {
            Some(scroll) if scroll.width > 0. => (scroll.offset, scroll.width),
            Some(scroll) => (scroll.offset, guess),
            None => (0., guess),
        }
    }

    /// Where a row of the table was drawn: its width becomes the
    /// table's, and a width other than the one it was laid out for
    /// draws again.
    pub fn note(
        &mut self,
        (id, row): RowKey,
        bounds: Bounds<Pixels>,
        assumed: f32,
        window: &mut Window,
    ) {
        let scroll = self.scrolls.entry(id).or_default();
        scroll.rows.push((row, bounds));
        let width = f32::from(bounds.size.width);
        scroll.bounds = Some(match scroll.bounds {
            Some(drawn) => drawn.union(&bounds),
            None => bounds,
        });
        if (scroll.width - width).abs() > 0.5 {
            scroll.width = width;
        }
        if (assumed - width).abs() > 0.5 {
            window.refresh();
        }
    }

    /// Scrolls the table by `by` pixels; whether it can scroll at all.
    pub fn scroll_by(&mut self, id: BlockId, by: f32) -> bool {
        let Some(scroll) = self.scrolls.get_mut(&id) else { return false };
        let most = (scroll.total - scroll.width).max(0.);
        if most <= 0. {
            return false;
        }
        scroll.offset = (scroll.offset + by).clamp(0., most);
        true
    }

    /// Where table `id` was drawn in the frame being drawn, once its
    /// rows are, or in the last one between frames.
    pub fn drawn(&self, id: BlockId) -> Option<Drawn> {
        let scroll = self.scrolls.get(&id)?;
        let columns = self.laid.get(&id)?.clone();
        let bounds = scroll.bounds?;
        let mut rows = scroll.rows.clone();
        rows.sort_by(|a, b| f32::from(a.1.origin.y).total_cmp(&f32::from(b.1.origin.y)));
        let (column_ids, last_row) = (scroll.column_ids.clone(), scroll.last_row);
        Some(Drawn { bounds, rows, offset: scroll.offset, columns, column_ids, last_row })
    }

    /// The tables whose rows were drawn in the frame being drawn, or in
    /// the last one between frames.
    pub fn drawn_now(&self) -> Vec<BlockId> {
        let mut out: Vec<BlockId> =
            self.scrolls.iter().filter(|(_, s)| s.bounds.is_some()).map(|(id, _)| *id).collect();
        out.sort();
        out
    }

    /// Where table `id` was drawn in the last frame.
    pub fn drawn_last_frame(&self, id: BlockId) -> Option<Drawn> {
        self.last_drawn.get(&id).cloned()
    }

    /// The tables drawn in the last frame.
    pub fn drawn_last(&self) -> Vec<BlockId> {
        let mut out: Vec<BlockId> =
            self.scrolls.iter().filter(|(_, s)| s.last.is_some()).map(|(id, _)| *id).collect();
        out.sort();
        out
    }

    pub(crate) fn set_offset(&mut self, id: BlockId, offset: f32) {
        if let Some(scroll) = self.scrolls.get_mut(&id) {
            scroll.offset = offset.clamp(0., (scroll.total - scroll.width).max(0.));
        }
    }

    /// When the head moved to another cell: scrolls its table so that
    /// the cell's column is in view.
    pub fn follow(&mut self, doc: &Document, selection: &Selection, rem: f32) {
        let head = match selection {
            Selection::CellText { table, cell, .. } => Some((*table, *cell)),
            Selection::Cells { table, rows, columns } => {
                rows.last().zip(columns.last()).map(|(r, c)| (*table, CellKey::new(*r, *c)))
            }
            _ => None,
        };
        if head == self.head {
            return;
        }
        let Some((id, cell)) = head else {
            self.head = None;
            return;
        };
        // A table not drawn yet is tried again on the next frame, once
        // its rows' width is known.
        let Some(scroll) = self.scrolls.get_mut(&id).filter(|scroll| scroll.width > 0.) else {
            return;
        };
        self.head = head;
        let Some(table) = drawn_table(doc, id) else { return };
        let Some(ix) = table.column_index(cell.column) else { return };
        let laid = Columns::new(table.columns(), scroll.width, rem);
        scroll.offset = laid.reveal(ix, scroll.offset, scroll.width);
    }

    /// Lets go of tables no longer in the document.
    fn prune(&mut self, doc: &Document) {
        if self.scrolls.len() > 64 {
            self.scrolls.retain(|id, _| drawn_table(doc, *id).is_some());
        }
    }

    /// The tables drawn in the last frame that are wider than their rows.
    fn scrolling(&self) -> Vec<BlockId> {
        let wide = |s: &Scroll| s.last.is_some() && s.total > s.width + 0.5;
        let mut out: Vec<BlockId> =
            self.scrolls.iter().filter(|(_, s)| wide(s)).map(|(id, _)| *id).collect();
        out.sort();
        out
    }
}

/// A wheel or swipe over a table row: a mostly sideways one, or a
/// vertical one with Shift held, scrolls the table and not the editor.
pub(crate) fn wheel(
    tables: &SharedTables,
    id: BlockId,
    event: &ScrollEvent,
    window: &mut Window,
    cx: &mut App,
) {
    let delta = event.delta.pixel_delta(window.line_height());
    let (x, y) = (f32::from(delta.x), f32::from(delta.y));
    let by = match (x.abs() > y.abs(), event.modifiers.shift) {
        (true, _) => -x,
        (false, true) => -y,
        (false, false) => return,
    };
    if tables.borrow_mut().scroll_by(id, by) {
        cx.stop_propagation();
        window.refresh();
    }
}

/// The scrollbar of one table, over the part of it in view.
#[derive(Clone)]
struct TableBar {
    id: BlockId,
    tables: SharedTables,
    list: ListState,
}

impl ScrollbarHandle for TableBar {
    fn viewport_bounds(&self) -> Bounds<Pixels> {
        let tables = self.tables.borrow();
        let drawn = tables.scrolls.get(&self.id).and_then(|s| s.bounds.or(s.last));
        drawn.map(|drawn| drawn.intersect(&self.list.viewport_bounds())).unwrap_or_default()
    }

    fn offset(&self) -> Point<Pixels> {
        let offset = self.tables.borrow().scrolls.get(&self.id).map_or(0., |s| s.offset);
        point(px(-offset), px(0.))
    }

    fn set_offset(&self, offset: Point<Pixels>) {
        self.tables.borrow_mut().set_offset(self.id, -f32::from(offset.x));
    }

    fn content_size(&self) -> Size<Pixels> {
        let total = self.tables.borrow().scrolls.get(&self.id).map_or(0., |s| s.total);
        size(px(total), self.viewport_bounds().size.height)
    }
}

impl EditorView {
    /// Before a frame's rows: measures what the last frame built and
    /// brings the head's column into view.
    pub(crate) fn table_frame(
        &mut self,
        doc: &Document,
        selection: &Selection,
        window: &mut Window,
    ) {
        self.table_drag_edges(window);
        let leaves = &self.frame.borrow().leaves;
        let mut tables = self.tables.borrow_mut();
        tables.begin_frame(leaves);
        tables.rem = window.rem_size();
        let (rem, line) = (f32::from(window.rem_size()), f32::from(window.line_height()));
        tables.heights.set_metrics(rem, line);
        tables.follow(doc, selection, f32::from(window.rem_size()));
        tables.prune(doc);
    }

    /// A scrollbar for each table in view that is wider than its rows.
    /// Also measures the cells this frame built, once the rows are laid
    /// out and their leaves are known.
    pub(crate) fn render_table_bars(&self) -> Vec<AnyElement> {
        let ids = self.tables.borrow().scrolling();
        let keys = self.keys.borrow();
        let (tables, frame) = (self.tables.clone(), self.frame.clone());
        let measure = canvas(
            move |_, _, _| {
                let mut tables = tables.borrow_mut();
                let measured = tables.heights.measure(&frame.borrow().leaves);
                tables.counts.measured += measured;
            },
            |_, _, _, _| {},
        );
        let measure = measure.absolute().size_0().into_any_element();
        let bars = ids.into_iter().filter_map(|id| {
            let bar = TableBar { id, tables: self.tables.clone(), list: self.list.clone() };
            let key = keys.get(id)?;
            let bar = Scrollbar::horizontal(&bar).id(("table-bar", key as usize));
            Some(div().absolute().top_0().left_0().size_full().child(bar).into_any_element())
        });
        std::iter::once(measure).chain(bars).collect()
    }

    /// How much work frames have done drawing tables. For tests.
    #[doc(hidden)]
    pub fn table_counts(&self) -> TableCounts {
        self.tables.borrow().counts
    }

    /// The scrollbar of a table wider than its rows, drawn in the last
    /// frame; `None` for any other table. For tests.
    #[doc(hidden)]
    pub fn table_scrollbar(&self, table: BlockId) -> Option<impl ScrollbarHandle + use<>> {
        self.tables.borrow().scrolling().contains(&table).then(|| TableBar {
            id: table,
            tables: self.tables.clone(),
            list: self.list.clone(),
        })
    }

    /// How far a table is scrolled sideways, in pixels. For tests.
    #[doc(hidden)]
    pub fn table_offset(&self, table: BlockId) -> f32 {
        self.tables.borrow().scrolls.get(&table).map_or(0., |scroll| scroll.offset)
    }

    /// Scrolls a table sideways to `offset` pixels, as its scrollbar does.
    #[doc(hidden)]
    pub fn scroll_table(&mut self, table: BlockId, offset: f32, cx: &mut Context<Self>) {
        self.tables.borrow_mut().set_offset(table, offset);
        cx.notify();
    }
}

/// Rows of a table drawn per frame, for [`crate::cell_heights`].
pub(crate) type RowKey = (BlockId, RowId);
