// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The element that wraps the drawn blocks. It collects each text
//! leaf's geometry while the blocks prepaint, registers the platform
//! text input handler, and paints the caret.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;

use editor_model::BlockId;
use ui::base::text::editor_host::{
    Caret, LeafGeometry, TextLine, TextLineKind, collect_leaf_geometry_with_lines,
};
use ui::{
    AnyElement, App, Bounds, DispatchPhase, Element, ElementId, ElementInputHandler, Entity,
    FocusHandle, GlobalElementId, Hsla, InspectorElementId, IntoElement, LayoutId, ListOffset,
    ListState, MouseMoveEvent, MouseUpEvent, Pixels, Window, fill, px, size,
};

use crate::rows::Drawn;
use crate::view::EditorView;

/// How wide the caret is drawn.
const CARET_WIDTH: Pixels = px(2.);

/// What the last frame drew: each text leaf's geometry by key, and
/// the rows it asked for, in visual order, with the blocks they stand
/// for. A row just outside the view is asked for but has no geometry.
#[derive(Default)]
pub struct Frame {
    pub leaves: HashMap<u64, LeafGeometry>,
    /// Where lists of columns were drawn, and a drag of their widths.
    pub columns: crate::columns_view::ColumnFrame,
    pub order: Vec<(u64, BlockId)>,
    /// Where the format toolbar was drawn, when it was.
    pub toolbar: Option<Bounds<Pixels>>,
    /// Whether the toolbar's row of colors is open, and where it was
    /// drawn.
    pub palette_open: bool,
    pub palette: Option<Bounds<Pixels>>,
    /// The toolbar button, and the swatch of its row of colors, that
    /// the keys have moved to, while the toolbar has the keys.
    pub toolbar_focus: Option<usize>,
    pub palette_focus: Option<usize>,
    /// Where each heading's entry in a table of contents was drawn.
    pub contents: HashMap<BlockId, Bounds<Pixels>>,
    /// Where the language button of a code block, and each entry of an
    /// open list of languages, were drawn.
    pub language_buttons: HashMap<BlockId, Bounds<Pixels>>,
    pub language_choices: HashMap<usize, Bounds<Pixels>>,
    /// Where a callout's icon, and each entry of an open list of icons,
    /// were drawn.
    pub icon_buttons: HashMap<BlockId, Bounds<Pixels>>,
    pub icon_choices: HashMap<usize, Bounds<Pixels>>,
    last_choice: Option<(BlockId, usize)>,
    /// Where each row was drawn, and where its text starts.
    pub rows: HashMap<BlockId, (Bounds<Pixels>, Pixels)>,
    /// The rows that start at the right, with their handles there.
    pub from_right: HashSet<BlockId>,
    /// How many frame marks each row drew.
    pub marks: HashMap<BlockId, usize>,
    /// The line that shows where dragged blocks would go.
    pub drop_line: Option<Bounds<Pixels>>,
    /// The cell a press went down in, and the offset in its text, while
    /// a drag from there may select its text, then cells (B37).
    pub cell_press: Option<crate::cell_drag::CellPress>,
    /// Where a press put the caret in a cell, until the next frame takes
    /// the side of its offset from it.
    pub pressed_at: Option<ui::Point<Pixels>>,
}

pub type SharedFrame = Rc<RefCell<Frame>>;

/// A row's height before it has been measured, in line heights.
const ROW_ESTIMATE: f32 = 1.5;

/// The selection's moving end, for this frame.
#[derive(Clone, Copy)]
pub struct Head {
    /// Its leaf and byte offset.
    pub key: u64,
    pub offset: usize,
    /// Its row, when this frame should bring it into view.
    pub row: Option<usize>,
    /// Whether the selection is a caret, which is drawn.
    pub caret: bool,
    /// Whether it is drawn after the character before it: at the end of
    /// the line above a wrap, or on that side where two directions meet.
    pub upstream: bool,
}

pub struct Surface {
    pub child: Option<AnyElement>,
    /// Other replicas' carets: leaf key, offset and color; and where
    /// they were laid out this frame.
    pub peers: Vec<(u64, usize, Hsla)>,
    pub peer_bars: Vec<(Bounds<Pixels>, Hsla)>,
    pub decorations: HashMap<u64, Vec<(Range<usize>, Hsla)>>,
    pub frame: SharedFrame,
    /// The rows the list asks for while it lays out.
    pub drawn: Drawn,
    pub head: Option<Head>,
    /// Whether the caret is in the shown half of its blink.
    pub caret_shown: bool,
    pub caret_color: Hsla,
    pub focus: FocusHandle,
    pub view: Entity<EditorView>,
    /// The list of rows.
    pub list: ListState,
    /// Whether to bring the head into view this frame, whether this
    /// frame is already a second try at that, and where to ask for one.
    pub reveal: bool,
    pub retry: bool,
    pub again: Rc<Cell<bool>>,
    /// The list width that row heights were last estimated for.
    pub estimated: Rc<Cell<Pixels>>,
    /// The page's list, in a view inside a synced block.
    pub page_list: Option<ListState>,
}

impl Surface {
    /// Paint composition as a temporary line, without changing the document or selection.
    fn composition_lines(&self, cx: &App) -> HashMap<u64, Vec<(Range<usize>, TextLine)>> {
        let view = self.view.read(cx);
        let state = view.state().read(cx);
        let Some((spot, range)) = state.composing() else { return HashMap::new() };
        let Some(key) = view.spot_key(spot) else { return HashMap::new() };
        let clause = state.marked_selection().map(|(_, selected)| selected);
        let lines = composition_ranges(range, clause)
            .into_iter()
            .map(|(part, kind)| (part, TextLine::new(kind, self.caret_color)))
            .collect();
        HashMap::from([(key, lines)])
    }

    /// Brings a caret inside a synced block into view in the page, whose
    /// list is laying out this frame and scrolls after it (B53).
    fn reveal_in_page(&self, head: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        let Some(list) = self.page_list.clone() else { return };
        if !self.focus.is_focused(window) {
            return;
        }
        window.defer(cx, move |window, _| {
            let view = list.viewport_bounds();
            let (above, below) = (head.origin.y - view.origin.y, head.bottom() - view.bottom());
            let down = if above < px(0.) { above } else { below.max(px(0.)) };
            if down != px(0.) && view.size.height > head.size.height {
                list.scroll_by(down);
                window.refresh();
            }
        });
    }
}

impl IntoElement for Surface {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for Surface {
    type RequestLayoutState = Option<AnyElement>;
    type PrepaintState = Option<Bounds<Pixels>>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Option<AnyElement>) {
        match self.child.take() {
            Some(mut child) => (child.request_layout(window, cx), Some(child)),
            None => (window.request_layout(Default::default(), [], cx), None),
        }
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        child: &mut Option<AnyElement>,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Bounds<Pixels>> {
        let decorations = std::mem::take(&mut self.decorations);
        let lines = self.composition_lines(cx);
        let (_, leaves) = collect_leaf_geometry_with_lines(decorations, lines, || {
            if let Some(child) = child {
                child.prepaint(window, cx);
            }
        });
        let head = self.head.and_then(|head| {
            let leaf = leaves.get(&head.key)?;
            let offset = head.offset.min(leaf.len());
            let caret = if head.upstream { Caret::upstream(offset) } else { Caret::new(offset) };
            let at = leaf.position_for_caret(caret);
            Some(Bounds::new(at, size(CARET_WIDTH, leaf.caret_height())))
        });
        self.peer_bars = (self.peers.iter())
            .filter_map(|(key, offset, color)| {
                let leaf = leaves.get(key)?;
                let at = leaf.position_for_caret(Caret::new((*offset).min(leaf.len())));
                Some((Bounds::new(at, size(CARET_WIDTH, leaf.caret_height())), *color))
            })
            .collect();
        {
            let mut frame = self.frame.borrow_mut();
            frame.leaves = leaves;
            frame.order = self.drawn.borrow().values().copied().collect();
        }
        // The list forgets every height when its width changes. Rows
        // it has not measured get an estimate, so the scrollbar spans
        // the whole document from the first frame.
        let view = self.list.viewport_bounds();
        if self.estimated.get() != view.size.width {
            self.estimated.set(view.size.width);
            let estimate = window.line_height() * ROW_ESTIMATE;
            let _ = self.list.clone().with_uniform_item_height(estimate);
        }
        // Follow a newly focused choice once, so scrolling by hand still works.
        let state = self.view.read(cx).state().read(cx);
        let choice = state.icon_picker().or(state.language_picker()).zip(state.picker_focus());
        let target = {
            let mut frame = self.frame.borrow_mut();
            let changed = frame.last_choice != choice;
            let bounds = choice.and_then(|(_, at)| {
                frame.icon_choices.get(&at).or_else(|| frame.language_choices.get(&at)).copied()
            });
            frame.last_choice = bounds.and(choice);
            bounds.filter(|_| changed)
        };
        let reveal = target.is_some() || self.reveal;
        match (reveal, target.or(head), self.head.and_then(|head| head.row)) {
            (true, Some(head), _) => {
                let (top, bottom) = (head.origin.y, head.origin.y + head.size.height);
                let (view_top, view_bottom) = (view.origin.y, view.origin.y + view.size.height);
                let down = if top < view_top {
                    top - view_top
                } else if bottom > view_bottom {
                    bottom - view_bottom
                } else {
                    px(0.)
                };
                self.reveal_in_page(head, window, cx);
                if down != px(0.) && view.size.height > head.size.height {
                    self.list.scroll_by(down);
                    window.refresh();
                }
            }
            // The estimates put the head's row out of view: start the
            // view at that row, which cannot miss, and line up again.
            (true, None, Some(row)) if !self.retry => {
                self.list.scroll_to(ListOffset { item_ix: row, offset_in_item: px(0.) });
                self.again.set(true);
                window.refresh();
            }
            _ => {}
        }
        head.filter(|_| self.head.is_some_and(|head| head.caret))
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        child: &mut Option<AnyElement>,
        caret: &mut Option<Bounds<Pixels>>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(child) = child {
            child.paint(window, cx);
        }
        // A drag follows the pointer wherever it goes, so the view
        // hears every move and release in the window.
        let view = self.view.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble {
                view.update(cx, |view, cx| view.mouse_move(event, window, cx));
            }
        });
        let view = self.view.clone();
        window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
            if phase == DispatchPhase::Bubble {
                view.update(cx, |view, cx| {
                    view.end_drag();
                    view.release_blocks(cx);
                });
            }
        });
        let handler = ElementInputHandler::new(bounds, self.view.clone());
        window.handle_input(&self.focus, handler, cx);
        for (bar, color) in &self.peer_bars {
            window.paint_quad(fill(*bar, *color));
        }
        if let Some(caret) = caret
            && self.caret_shown
            && self.focus.is_focused(window)
        {
            window.paint_quad(fill(*caret, self.caret_color));
        }
    }
}

/// Show the active conversion clause with a solid line and the rest dotted.
fn composition_ranges(
    range: Range<usize>,
    clause: Option<Range<usize>>,
) -> Vec<(Range<usize>, TextLineKind)> {
    use TextLineKind::{DottedUnderline, Underline};
    let Some(active) = clause.filter(|part| !part.is_empty()) else {
        return vec![(range, DottedUnderline)];
    };
    [
        (range.start..active.start, DottedUnderline),
        (active.clone(), Underline),
        (active.end..range.end, DottedUnderline),
    ]
    .into_iter()
    .filter(|(part, _)| !part.is_empty())
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use TextLineKind::{DottedUnderline, Underline};

    #[test]
    fn only_the_converting_clause_gets_a_solid_line() {
        let parts = composition_ranges(1..10, Some(4..7));
        assert_eq!(parts, [(1..4, DottedUnderline), (4..7, Underline), (7..10, DottedUnderline)]);
        assert_eq!(composition_ranges(1..4, Some(4..4)), [(1..4, DottedUnderline)]);
        assert_eq!(composition_ranges(1..4, Some(1..4)), [(1..4, Underline)]);
    }
}
