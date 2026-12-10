// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Live mention labels (B29). A mention in a row being drawn asks the
//! host once, while the editor lives, for its current label; the
//! answer is drawn in place of the saved label and never written into
//! the document, so exports and editors without a host keep showing
//! the saved one.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use editor_model::{Block, Content};
use ui::{App, Task, WeakEntity};

use crate::host::Hosted;
use crate::media::Media;
use crate::view::EditorView;

/// How many different mentions (kind and ID) one editor asks about.
/// Past it, a mention not asked yet shows its saved label.
pub const MOST_LIVE_LABELS: usize = 4_096;

/// A mention's kind and ID.
pub(crate) type MentionKey = (String, String);

enum Label {
    /// Asked; the work is dropped with the editor or its host.
    Asking { _work: Task<()> },
    /// Answered: the label to draw, or `None` to keep the saved one.
    Known(Option<String>),
}

/// One editor's live labels, kept while it lives and forgotten with
/// its host.
#[derive(Default)]
pub(crate) struct Labels {
    known: HashMap<MentionKey, (Label, u64)>,
    /// How many answers changed what a mention draws.
    stamps: u64,
}

impl Labels {
    /// The current label of a mention, when the host gave one.
    pub fn live(&self, key: &MentionKey) -> Option<&str> {
        match self.known.get(key) {
            Some((Label::Known(Some(label)), _)) => Some(label),
            _ => None,
        }
    }

    /// A number that changes whenever what `key` draws changes: zero
    /// while it shows its saved label.
    pub fn stamp(&self, key: &MentionKey) -> u64 {
        self.known.get(key).map_or(0, |(_, stamp)| *stamp)
    }

    /// Whether the host was asked about `key`.
    pub fn asked(&self, key: &MentionKey) -> bool {
        self.known.contains_key(key)
    }

    /// Asks `host` about every mention in `keys` not asked yet; an
    /// answer that changes a label draws `view` again.
    pub fn ask(
        media: &Rc<RefCell<Media>>,
        host: &Hosted,
        keys: &[MentionKey],
        view: &WeakEntity<EditorView>,
        cx: &mut App,
    ) {
        for key in keys {
            let full = {
                let labels = &media.borrow().labels;
                if labels.asked(key) {
                    continue;
                }
                labels.known.len() >= MOST_LIVE_LABELS
            };
            if full {
                return;
            }
            let future = host.mention(&key.0, &key.1);
            let (weak, answered, view) = (Rc::downgrade(media), key.clone(), view.clone());
            let task = cx.spawn(async move |cx| {
                let label = future.await.map(|hit| hit.label);
                let Some(media) = weak.upgrade() else { return };
                if settle(&media, answered, label) {
                    let _ = view.update(cx, |_, cx| cx.notify());
                }
            });
            media.borrow_mut().labels.known.insert(key.clone(), (Label::Asking { _work: task }, 0));
        }
    }
}

/// Keeps the answer for `key`; `true` when it changes what is drawn.
/// An empty label keeps the saved one; a long one is cut to the limit
/// of a saved label.
fn settle(media: &Rc<RefCell<Media>>, key: MentionKey, label: Option<String>) -> bool {
    let label = label
        .map(|label| editor_commands::cut_to(&label, editor_commands::MOST_LABEL_BYTES))
        .filter(|label| !label.is_empty());
    let mut media = media.borrow_mut();
    let labels = &mut media.labels;
    // An answer for a host that was replaced is dropped with its work;
    // one that finds no question waiting is not kept.
    if !matches!(labels.known.get(&key), Some((Label::Asking { .. }, _))) {
        return false;
    }
    let stamp = match label.is_some() {
        true => {
            labels.stamps += 1;
            labels.stamps
        }
        false => 0,
    };
    let drawn = label.is_some();
    // The work that gave the answer is let go after the borrow.
    let done = labels.known.insert(key, (Label::Known(label), stamp));
    drop(media);
    drop(done);
    drawn
}

/// The mentions in `block`'s text the host can be asked about, each
/// once, in order. A mention that came from elsewhere with an empty ID,
/// or a kind or ID past its limit (B27), keeps its saved label. A date
/// is drawn from its date and not asked about.
pub(crate) fn mentions_in(block: &Block) -> Vec<MentionKey> {
    let Content::Inline(text) = &block.content else { return Vec::new() };
    mentions_in_text(text)
}

/// The mentions in a text, a block's or a cell's, each once.
pub(crate) fn mentions_in_text(text: &editor_model::InlineText) -> Vec<MentionKey> {
    let mut seen = HashSet::new();
    let atoms = text.spans().filter_map(|(_, run)| run.atom.as_ref());
    let mentions = atoms.filter(|atom| editor_model::date_of(atom).is_none());
    let keys = mentions.filter_map(editor_commands::mention_of).filter(|(kind, id, _)| {
        let id_fits = !id.is_empty() && id.len() <= editor_blocks::media::MOST_REFERENCE_BYTES;
        id_fits && !kind.is_empty() && kind.len() <= editor_model::names::MOST_NAME_BYTES
    });
    keys.filter(|(kind, id, _)| seen.insert((*kind, *id)))
        .map(|(kind, id, _)| (kind.to_owned(), id.to_owned()))
        .collect()
}

impl EditorView {
    /// What `block`'s text is drawn as, each mention as the label it
    /// shows. For tests.
    #[doc(hidden)]
    pub fn drawn_text(&self, block: editor_model::BlockId, cx: &App) -> Option<String> {
        let doc = self.state.read(cx).snapshot();
        let Content::Inline(text) = &doc.get(block)?.content else { return None };
        let media = self.custom.media.borrow();
        let parts = text.spans().map(|(range, run)| match &run.atom {
            Some(atom) => crate::nodes::atom_shown(atom, &media.labels),
            None => text.text().get(range).unwrap_or_default().to_owned(),
        });
        Some(parts.collect())
    }

    /// The length of the text of `block` the last frame drew, in
    /// document bytes; `None` when it was not drawn. For tests.
    #[doc(hidden)]
    pub fn drawn_len(&self, block: editor_model::BlockId) -> Option<usize> {
        let key = self.keys.borrow().get(block)?;
        self.frame.borrow().leaves.get(&key).map(|leaf| leaf.len())
    }
}
