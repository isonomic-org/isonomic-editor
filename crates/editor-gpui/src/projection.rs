// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What frames keep from each other: the rows in document order and
//! each drawn block's node, so that a frame redoes only what changed.
//!
//! Both are checked against the revisions the document stamps on a
//! block, and on its ancestors, whenever anything in it changes. A
//! node is reused while its block's revision and what it is drawn with
//! are the same, the current labels of its mentions among them. The
//! rows are reused whole while no block was added, removed or moved
//! since they were listed; otherwise they are listed again, reusing
//! the rows under every block whose revision is the same.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use editor_model::{Block, BlockId, CellKey, Document, InlineText, base_direction, kinds};
use ui::SharedString;
use ui::base::text::editor_host::{BlockNode, ParagraphAlign};

use crate::colors::Highlights;
use crate::direction::layout_direction;
use crate::flat::{Flat, TableRows, drawn_table};
use crate::labels::{Labels, MentionKey, mentions_in, mentions_in_text};
use crate::nodes::{node_for, paragraph};
use crate::state::EditorState;

/// How much work the projection has done since the view was made.
/// Tests watch these to keep frames from redoing what did not change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProjectionCounts {
    /// Blocks turned into nodes.
    pub nodes: usize,
    /// Blocks whose children were listed again.
    pub subtrees: usize,
    /// Times the rows were listed again.
    pub orders: usize,
    /// Table rows listed again: a table's rows are listed only when its
    /// list of rows changed, or it is new to the view.
    pub rows: usize,
    /// Table cells turned into nodes.
    pub cells: usize,
}

/// What a node was made from.
#[derive(Clone, PartialEq)]
struct Made {
    rev: u64,
    key: u64,
    number: u32,
    highlight: Highlights,
    hint: Option<SharedString>,
    rtl: bool,
}

/// A node kept from an earlier frame: what it was made from, the
/// mentions in it with what their labels were stamped, and the node.
struct Kept {
    made: Made,
    mentions: Rc<[MentionKey]>,
    stamps: Vec<u64>,
    node: Rc<BlockNode>,
}

impl Kept {
    fn fresh(&self, made: &Made, labels: &Labels) -> bool {
        let stamps = self.mentions.iter().map(|key| labels.stamp(key));
        self.made == *made && stamps.eq(self.stamps.iter().copied())
    }
}

#[derive(Default)]
pub(crate) struct Projection {
    /// The store generation the cache was made under. A store swapped
    /// in through `EditorState::store_mut`, or a full read of the same
    /// store, starts a new generation whose revisions start again, so
    /// nothing kept from before it can be trusted. A change merged
    /// from another replica keeps the generation, and with it every
    /// node whose block it did not touch.
    generation: Option<u64>,
    /// The document revision the rows were last checked at.
    revision: u64,
    /// The state's count of changes made from outside it, as of then.
    outside: u64,
    collapsed: HashSet<BlockId>,
    order: Option<Rc<Vec<Flat>>>,
    /// The rows under a block with children, itself first, and the
    /// block's revision when they were listed.
    subtrees: HashMap<BlockId, (u64, Rc<[Flat]>)>,
    tables: TableRows,
    nodes: HashMap<BlockId, Kept>,
    /// Each drawn cell's node, by table and cell (B38).
    cells: HashMap<(BlockId, CellKey), Kept>,
    counts: ProjectionCounts,
}

impl Projection {
    pub(crate) fn counts(&self) -> ProjectionCounts {
        self.counts
    }

    /// The blocks drawn as rows, in document order: all but those
    /// inside a collapsed toggle. The same as
    /// [`EditorState::visible_order`].
    pub(crate) fn order(&mut self, doc: &Document, state: &EditorState) -> Rc<Vec<Flat>> {
        let generation = state.store.generation();
        if self.generation != Some(generation) || doc.revision() < self.revision {
            *self = Self { generation: Some(generation), counts: self.counts, ..Self::default() };
        }
        if state.collapsed != self.collapsed {
            self.collapsed = state.collapsed.clone();
            self.subtrees.clear();
            self.order = None;
        }
        let moved = state.outside != self.outside || state.shape_at > self.revision;
        (self.revision, self.outside) = (doc.revision(), state.outside);
        match &self.order {
            Some(order) if !moved => order.clone(),
            _ => {
                let order = Rc::new(self.list(doc));
                self.order = Some(order.clone());
                order
            }
        }
    }

    /// Lists the rows again, reusing those under unchanged blocks.
    fn list(&mut self, doc: &Document) -> Vec<Flat> {
        self.counts.orders += 1;
        if self.subtrees.len() > doc.len() {
            self.subtrees.retain(|id, _| doc.contains(*id));
        }
        self.tables.prune(doc);
        let mut out = Vec::with_capacity(doc.len());
        // Each open block: the parent, its next child, and where its
        // own rows start.
        let mut stack: Vec<(Option<BlockId>, usize, usize)> = vec![(None, 0, 0)];
        while let Some((parent, next, start)) = stack.last().copied() {
            let Some(id) = doc.children(parent).get(next).copied() else {
                stack.pop();
                if let Some(parent) = parent {
                    self.subtrees.insert(parent, (doc.rev(parent), out[start..].into()));
                }
                continue;
            };
            if let Some(top) = stack.last_mut() {
                top.1 += 1;
            }
            // A list of columns is one row, which draws its columns'
            // blocks side by side.
            let columns = crate::columns_view::is_column_list(doc, id);
            if doc.children(Some(id)).is_empty() || columns {
                match drawn_table(doc, id) {
                    Some(table) => {
                        out.extend_from_slice(&self.tables.of(id, table, &mut self.counts.rows))
                    }
                    None => out.push(Flat::block(id)),
                }
                continue;
            }
            let rev = doc.rev(id);
            if let Some((made, rows)) = self.subtrees.get(&id)
                && *made == rev
            {
                out.extend_from_slice(rows);
                continue;
            }
            out.push(Flat::block(id));
            if self.collapsed.contains(&id) && doc.get(id).is_some_and(|b| b.kind.is(kinds::TOGGLE))
            {
                self.subtrees.insert(id, (rev, Rc::from([Flat::block(id)])));
                continue;
            }
            self.counts.subtrees += 1;
            stack.push((Some(id), 0, out.len() - 1));
        }
        out
    }

    /// The node that draws `block`, made again only when the block or
    /// what it is drawn with changed, and the mentions in it.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn node(
        &mut self,
        doc: &Document,
        block: &Block,
        key: u64,
        number: u32,
        highlight: Highlights,
        hint: Option<SharedString>,
        rtl: bool,
        labels: &Labels,
    ) -> (Rc<BlockNode>, Rc<[MentionKey]>) {
        let made = Made { rev: doc.rev(block.id), key, number, highlight, hint: hint.clone(), rtl };
        if let Some(kept) = self.nodes.get(&block.id)
            && kept.fresh(&made, labels)
        {
            return (kept.node.clone(), kept.mentions.clone());
        }
        self.counts.nodes += 1;
        if self.nodes.len() > 2 * doc.len() {
            self.nodes.retain(|id, _| doc.contains(*id));
        }
        let node =
            Rc::new(node_for(doc, block, key, number, highlight, hint.as_deref(), rtl, labels));
        // The same block at the same revision holds the same mentions.
        let mentions = match self.nodes.get(&block.id) {
            Some(kept) if kept.made.rev == made.rev => kept.mentions.clone(),
            _ => mentions_in(block).into(),
        };
        let stamps = mentions.iter().map(|key| labels.stamp(key)).collect();
        let kept = Kept { made, mentions: mentions.clone(), stamps, node: node.clone() };
        self.nodes.insert(block.id, kept);
        (node, mentions)
    }
}

/// What a cell's node is drawn with, besides its text.
pub(crate) struct CellLook {
    pub key: u64,
    pub highlight: Highlights,
    pub align: Option<ParagraphAlign>,
}

impl Projection {
    /// The node that draws a table cell, made again only when the
    /// cell's text, its leaf key, its alignment or the labels of its
    /// mentions changed. A keystroke in a cell so projects that cell
    /// alone, whatever the table's size (B38).
    pub(crate) fn cell(
        &mut self,
        doc: &Document,
        (table, cell): (BlockId, CellKey),
        text: Option<&InlineText>,
        look: CellLook,
        labels: &Labels,
    ) -> Rc<BlockNode> {
        let rev = drawn_table(doc, table).map_or(0, |found| found.revision(cell));
        let hint = look.align.map(|align| SharedString::new_static(align_name(align)));
        let made =
            Made { rev, key: look.key, number: 0, highlight: look.highlight, hint, rtl: false };
        if let Some(kept) = self.cells.get(&(table, cell))
            && kept.fresh(&made, labels)
        {
            return kept.node.clone();
        }
        self.counts.cells += 1;
        if self.cells.len() > 4096 {
            self.cells.retain(|(id, cell), _| {
                drawn_table(doc, *id).is_some_and(|found| found.has_cell(*cell))
            });
        }
        let empty = InlineText::new();
        let text = text.unwrap_or(&empty);
        // A cell reads the way its own text does.
        let reads = base_direction(text.text()).map(|own| layout_direction(own.is_rtl()));
        let leaf = paragraph(text, look.key, look.highlight, None, look.align, reads, labels);
        let node = Rc::new(BlockNode::Paragraph(leaf));
        let mentions: Rc<[MentionKey]> = mentions_in_text(text).into();
        let stamps = mentions.iter().map(|key| labels.stamp(key)).collect();
        self.cells.insert((table, cell), Kept { made, mentions, stamps, node: node.clone() });
        node
    }
}

/// A name for an alignment, so a cell whose column's alignment changed
/// is made again.
fn align_name(align: ParagraphAlign) -> &'static str {
    match align {
        ParagraphAlign::Center => "center",
        ParagraphAlign::End => "end",
        ParagraphAlign::Justify => "justify",
        _ => "start",
    }
}
