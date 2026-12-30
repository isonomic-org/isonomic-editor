// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The text that holds the caret, for assistive technology (B15): its
//! characters, words and lines, where they are drawn, and the caret or
//! selection in it. The view draws it, out of sight, as a text field
//! inside the editor's element, one for each block or cell, and marks
//! it as what has the focus: moving to another block is a move to
//! another field, which is read out, and moving within the text moves
//! the selection in the field. The rows keep their own roles.

use editor_commands as cmd;
use editor_model::{Document, Selection};
use ui::accesskit::{self, Node, NodeId, TextPosition, TextSelection};
use ui::base::TestSupportExt as _;
use ui::base::text::editor_host::Caret;
use ui::{
    AnyElement, Context, InteractiveElement as _, IntoElement as _, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use unicode_segmentation::UnicodeSegmentation as _;

use crate::EditorView;
use crate::surface::Head;

/// The most characters one run holds: words are given by a character's
/// place in its run, in one byte.
const MOST_RUN: usize = 255;
/// The most bytes of text whose characters are placed on screen and
/// whose wrapped lines are told apart. Longer text is given by its line
/// breaks alone.
const MOST_PLACED: usize = 10_000;

/// The text with the caret and what is selected in it, in bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FocusedText {
    /// What kind of block it is, or that it is a cell.
    pub label: SharedString,
    pub text: String,
    pub anchor: usize,
    pub head: usize,
}

/// The text `selection` has its moving end in. A selection from another
/// block starts at the edge of the text it comes from. `None` when no
/// text has it: whole blocks or whole cells are selected.
pub fn focused_text(doc: &Document, selection: &Selection) -> Option<FocusedText> {
    let (label, text, anchor, head) = match selection {
        Selection::Text { anchor, head } => {
            let block = doc.get(head.block).filter(|_| doc.edits_text(head.block))?;
            let text = block.content.text();
            let from = match anchor.block == head.block {
                true => anchor.offset,
                false if doc.path(anchor.block)? < doc.path(head.block)? => 0,
                false => text.len(),
            };
            (crate::announce::kind_name(block.kind.as_str(), &block.props), text, from, head.offset)
        }
        Selection::CellText { table, cell, anchor, head, .. } => {
            let text = cmd::table_of(doc, *table)?.cell(*cell)?.text();
            ("table cell".to_owned(), text, *anchor, *head)
        }
        // Whole blocks or cells: no text has the caret.
        _ => return None,
    };
    Some(FocusedText {
        label: label.into(),
        text: text.to_owned(),
        anchor: anchor.min(text.len()),
        head: head.min(text.len()),
    })
}

/// Part of one line of the text: at most [`MOST_RUN`] characters.
#[derive(Clone, Debug, Default, PartialEq)]
struct Run {
    /// Where each character starts in the text, and where the last ends.
    starts: Vec<usize>,
    end: usize,
    value: String,
    lengths: Vec<u8>,
    words: Vec<u8>,
    /// Each character's left edge and width, from the run's left edge.
    places: Vec<(f32, f32)>,
    left: f32,
    top: f32,
    /// Whether it goes on the line of the run before it.
    continues: bool,
}

/// Where a caret is drawn: at a byte, on the line above a wrap there or
/// on the one below.
type Place<'a> = &'a dyn Fn(usize, bool) -> (f32, f32);

/// The text's lines as runs. There is always at least one, and one after
/// a line break that ends the text. A character is on a new line when it
/// is drawn more than half of `height`, a line's, away from the one that
/// starts the run: inline code sits a little lower on the same line.
fn runs(text: &str, place: Option<Place<'_>>, height: f32) -> Vec<Run> {
    let mut words = text.unicode_word_indices().map(|(at, _)| at).peekable();
    let mut out: Vec<Run> = Vec::new();
    let mut broken = true;
    let start = |at: usize, continues: bool| {
        let (left, top) = place.map_or((0., 0.), |place| place(at, false));
        Run { end: at, left, top, continues, ..Run::default() }
    };
    for (at, character) in text.grapheme_indices(true) {
        let end = at + character.len();
        let spot = place.map(|place| place(at, false));
        let wrapped = match (spot, out.last()) {
            (Some((_, top)), Some(run)) => (top - run.top).abs() > height / 2.,
            _ => false,
        };
        let full = out.last().is_some_and(|run| run.lengths.len() == MOST_RUN);
        if broken || wrapped || full {
            out.push(start(at, full && !broken && !wrapped));
        }
        broken = matches!(character, "\n" | "\r\n");
        let Some(run) = out.last_mut() else { continue };
        while words.next_if(|word| *word < at).is_some() {}
        if words.next_if(|word| *word < end).is_some() {
            run.words.push(run.lengths.len() as u8);
        }
        // A character's length is told in one byte: one longer, a letter
        // under a pile of marks, is told by its start.
        let mut told = character.len().min(u8::MAX as usize);
        while !character.is_char_boundary(told) {
            told -= 1;
        }
        run.value.push_str(&character[..told]);
        run.lengths.push(told as u8);
        run.starts.push(at);
        run.end = end;
        if let (Some(place), Some((left, _))) = (place, spot) {
            let width = if broken { 0. } else { (place(end, true).0 - left).max(0.) };
            run.places.push((left - run.left, width));
        }
    }
    if broken {
        out.push(start(text.len(), false));
    }
    out
}

/// The run and the character in it that a caret at byte `at` is before.
/// At a wrap it is on the line below, or on the one above when
/// `upstream`.
fn position(runs: &[Run], at: usize, upstream: bool) -> (usize, usize) {
    let after = runs.partition_point(|run| run.starts.first().copied().unwrap_or(run.end) <= at);
    let mut ix = after.saturating_sub(1);
    if upstream && ix > 0 && runs[ix].starts.first() == Some(&at) && !runs[ix].continues {
        // The line above ends here, unless it ends in a line break.
        if !runs[ix - 1].value.ends_with('\n') {
            ix -= 1;
        }
    }
    let run = &runs[ix];
    (ix, run.starts.partition_point(|start| *start < at))
}

/// The nodes of the runs, and the selection over them, with places
/// scaled to the screen's pixels.
fn nodes(
    runs: &[Run],
    ids: &[NodeId],
    selected: (usize, usize, bool),
    height: f32,
    scale: f32,
) -> (Vec<Node>, TextSelection) {
    let nodes = runs.iter().enumerate().map(|(ix, run)| {
        let mut node = Node::new(Role::TextRun);
        node.set_value(run.value.clone());
        node.set_character_lengths(run.lengths.clone());
        node.set_word_starts(run.words.clone());
        if run.continues {
            node.set_previous_on_line(ids[ix - 1]);
        }
        if runs.get(ix + 1).is_some_and(|next| next.continues) {
            node.set_next_on_line(ids[ix + 1]);
        }
        if height > 0. && run.places.len() == run.lengths.len() {
            node.set_text_direction(accesskit::TextDirection::LeftToRight);
            node.set_character_positions(
                run.places.iter().map(|(left, _)| left * scale).collect::<Vec<_>>(),
            );
            node.set_character_widths(
                run.places.iter().map(|(_, width)| width * scale).collect::<Vec<_>>(),
            );
            let right = run.places.iter().map(|(left, width)| left + width).fold(0., f32::max);
            node.set_bounds(rect(run.left, run.top, right, height, scale));
        }
        node
    });
    let (anchor, head, upstream) = selected;
    let at =
        |(ix, character_index): (usize, usize)| TextPosition { node: ids[ix], character_index };
    let focus = at(position(runs, head, upstream));
    let anchor = if anchor == head { focus } else { at(position(runs, anchor, false)) };
    (nodes.collect(), TextSelection { anchor, focus })
}

fn rect(left: f32, top: f32, width: f32, height: f32, scale: f32) -> accesskit::Rect {
    let at = |value: f32| f64::from(value * scale);
    accesskit::Rect { x0: at(left), y0: at(top), x1: at(left + width), y1: at(top + height) }
}

impl EditorView {
    /// The text with the caret, as a text field for assistive technology
    /// (B15). A menu that is open has the focus instead: its selected
    /// item is what is followed. Drawn after the rows, so it knows where
    /// this frame drew the text; its parts are made only while assistive
    /// technology is listening.
    pub(crate) fn render_focused_text(
        &self,
        head: Option<Head>,
        window: &Window,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let state = self.state.read(cx);
        if state.insert_menu().is_some() || state.block_menu().is_some() {
            return None;
        }
        let Head { key, upstream, .. } = head?;
        let FocusedText { label, text, anchor, head } =
            focused_text(&state.snapshot(), state.selection())?;
        let (frame, scale) = (self.frame.clone(), window.scale_factor());
        let read_only = state.is_read_only();
        let field = div()
            .id(("editor-focused-text", key))
            .role(Role::MultilineTextInput)
            .aria_label(label)
            .aria_active_descendant()
            .a11y_synthetic_children(move |builder| {
                let frame = frame.borrow();
                let leaf = frame.leaves.get(&key);
                let placed = leaf.filter(|_| text.len() <= MOST_PLACED);
                let place = placed.map(|leaf| {
                    move |at: usize, above: bool| {
                        let at = at.min(leaf.len());
                        let caret = if above { Caret::upstream(at) } else { Caret::new(at) };
                        let at = leaf.position_for_caret(caret);
                        (at.x.as_f32(), at.y.as_f32())
                    }
                });
                let height = placed.map_or(0., |leaf| leaf.line_height().as_f32());
                let runs = runs(&text, place.as_ref().map(|place| place as Place<'_>), height);
                let ids: Vec<NodeId> =
                    (0..runs.len()).map(|ix| builder.synthetic_node_id(ix)).collect();
                let (nodes, selection) =
                    nodes(&runs, &ids, (anchor, head, upstream), height, scale);
                for (id, node) in ids.into_iter().zip(nodes) {
                    builder.push_child(id, node);
                }
                let field = builder.parent_node();
                field.set_text_selection(selection);
                if read_only {
                    field.set_read_only();
                }
                if let Some(bounds) = leaf.map(|leaf| leaf.bounds()) {
                    let (at, size) = (bounds.origin, bounds.size);
                    let (width, height) = (size.width.as_f32(), size.height.as_f32());
                    field.set_bounds(rect(at.x.as_f32(), at.y.as_f32(), width, height, scale));
                }
            })
            .absolute()
            // Keep the field in the clipped layout. Its accessible bounds follow the leaf.
            .size(px(1.))
            .overflow_hidden()
            .test_support();
        Some(field.into_any_element())
    }
}

#[cfg(test)]
#[path = "focused_text_tests.rs"]
mod tests;
