// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Platform text input for the editor view.

use std::ops::Range;

use ui::{
    App, Bounds, Context, EntityInputHandler, Pixels, Point, UTF16Selection, Window, px, size,
};

use crate::compose::Spot;
use crate::units::{from_utf16, to_utf16};
use crate::view::EditorView;

impl EditorView {
    /// Replaces a range of the head's text, a block's or a cell's (or
    /// the text being composed, or the selection), and returns where the
    /// new text starts. `marked` text is still being composed: no input
    /// rule fires for it.
    fn replace(
        &mut self,
        range_utf16: Option<Range<usize>>,
        text: &str,
        marked: bool,
        cx: &mut Context<Self>,
    ) -> Option<(Spot, usize)> {
        self.state.update(cx, |state, cx| {
            // Typed with cells selected, text replaces the anchor cell's
            // (B37), in one step that starts from the cells.
            let spot = state.typing_spot()?;
            state.read_cells();
            let current = state.spot_text(spot);
            let composing = state.composing().filter(|(at, _)| *at == spot).map(|(_, r)| r);
            let before = state.snapshot().revision();
            let head = state.head_spot().map(|(_, head, _)| head);
            let previous = state.last_composition.take().filter(|(revision, at, range)| {
                *revision == before && *at == spot && Some(range.end) == head
            });
            let explicit = range_utf16
                .map(|range| from_utf16(&current, range.start)..from_utf16(&current, range.end));
            // A marked syllable may be rewritten after unmarking. Only
            // resume its exact range, never an arbitrary suffix at the caret.
            let separate = explicit.as_ref().is_some_and(|range| {
                let insertion = range.is_empty() && Some(range.start) == head;
                let resume = marked && previous.as_ref().is_some_and(|(_, _, last)| last == range);
                composing.as_ref() != Some(range) && !insertion && !resume
            });
            let continuing = composing.is_some() && !separate;
            state.store.join_next(continuing);
            // Keep the actual selection for undo. The replacement range
            // is only the target of this command.
            let range = explicit.or(composing);
            let replaced = range.as_ref().is_some_and(|r| !r.is_empty());
            let target = range.map(|r| spot.range(r));
            let selection = target.as_ref().unwrap_or(state.selection());
            let mut tx = if text.is_empty() {
                editor_commands::delete_selection(&state.snapshot(), selection)
            } else {
                let marks = state.pending.clone();
                editor_commands::insert_text(&state.snapshot(), selection, text, marks)
            };
            // The space after a completed composition is its own undo step.
            let space = text == " " && !marked && !replaced && state.selection().is_caret();
            let after_composition = space && previous.is_some();
            if let Some(tx) = tx.as_mut().filter(|_| separate || after_composition) {
                tx.intent = editor_model::Intent::Command;
            }
            if !marked && !text.is_empty() {
                state.pending = None;
            }
            if state.run(tx, cx) && !marked && !text.is_empty() {
                state.typed(text, cx);
            }
            state.store.join_next(false);
            let (now, head, _) = state.head_spot()?;
            let revision = state.snapshot().revision();
            if revision == before || now != spot {
                return None;
            }
            let start = head.checked_sub(text.len())?;
            if !text.is_empty() && (marked || continuing) {
                state.last_composition = Some((revision, spot, start..head));
            }
            Some((spot, start))
        })
    }

    /// The head's text, its offset in it and the anchor's.
    fn head_text(&self, cx: &App) -> Option<(Spot, usize, usize, String)> {
        let state = self.state.read(cx);
        let (spot, head, anchor) = state.head_spot()?;
        Some((spot, head, anchor, state.spot_text(spot)))
    }

    /// The leaf that draws a block's or a cell's text in the last frame.
    pub(crate) fn spot_key(&self, spot: Spot) -> Option<u64> {
        match spot {
            Spot::Block(id) => self.keys.borrow().get(id),
            Spot::Cell(table, cell) => self.keys.borrow().get_cell(table, cell),
        }
    }
}

/// Platform text input. Ranges count UTF-16 units within the text of
/// the block that holds the caret.
impl EntityInputHandler for EditorView {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        _: &mut Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<String> {
        let (.., text) = self.head_text(cx)?;
        text.get(from_utf16(&text, range.start)..from_utf16(&text, range.end)).map(str::to_owned)
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let (spot, head, anchor, text) = self.head_text(cx)?;
        // While text is marked, the input method is told what it
        // selected there.
        let marked = self.state.read(cx).marked_selection().filter(|(at, _)| *at == spot);
        if let Some((_, range)) = marked {
            let range = to_utf16(&text, range.start)..to_utf16(&text, range.end);
            return Some(UTF16Selection { range, reversed: false });
        }
        let (start, end) = (anchor.min(head), anchor.max(head));
        Some(UTF16Selection {
            range: to_utf16(&text, start)..to_utf16(&text, end),
            reversed: head < anchor,
        })
    }

    fn marked_text_range(&self, _: &mut Window, cx: &mut Context<Self>) -> Option<Range<usize>> {
        let (spot, .., text) = self.head_text(cx)?;
        let state = self.state.read(cx);
        let (_, range) = state.composing().filter(|(at, _)| *at == spot)?;
        Some(to_utf16(&text, range.start)..to_utf16(&text, range.end))
    }

    /// The marked text stays as it is and counts as typed.
    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| {
            if let Some(text) = state.unmark() {
                state.pending = None;
                state.typed(&text, cx);
                cx.notify();
            }
        });
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.replace(range, text, false, cx);
        self.state.update(cx, |state, _| state.composing = None);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        new_text: &str,
        new_selected_range: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((spot, start)) = self.replace(range, new_text, true, cx) else {
            self.state.update(cx, |state, _| state.composing = None);
            return;
        };
        self.state.update(cx, |state, cx| {
            state.mark(spot, start, new_text);
            if let Some(selected) = new_selected_range {
                let from = start + from_utf16(new_text, selected.start);
                let to = start + from_utf16(new_text, selected.end);
                state.select_marked(spot, from, to, cx);
            }
        });
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let (spot, .., text) = self.head_text(cx)?;
        let frame = self.frame.borrow();
        let leaf = frame.leaves.get(&self.spot_key(spot)?)?;
        let start = from_utf16(&text, range_utf16.start).min(leaf.len());
        Some(Bounds::new(leaf.position_for_index(start), size(px(1.), leaf.line_height())))
    }

    fn character_index_for_point(
        &mut self,
        at: Point<Pixels>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<usize> {
        let (spot, .., text) = self.head_text(cx)?;
        if let Spot::Cell(..) = spot {
            let frame = self.frame.borrow();
            let leaf = frame.leaves.get(&self.spot_key(spot)?)?;
            let bounds = leaf.bounds();
            let inside = at.y >= bounds.origin.y && at.y < bounds.origin.y + bounds.size.height;
            let mut offset = inside.then(|| leaf.index_for_position(at).min(text.len()))?;
            while !text.is_char_boundary(offset) {
                offset -= 1;
            }
            return Some(to_utf16(&text, offset));
        }
        let hit = self.position_at(at, cx)?;
        (Spot::Block(hit.block) == spot).then(|| to_utf16(&text, hit.offset))
    }
}
