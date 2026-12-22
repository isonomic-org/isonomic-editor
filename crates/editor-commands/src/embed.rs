// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Putting an embed or a button in a document.

use editor_model::{
    ActionButton, BlockId, BlockKind, Document, Embed, IdSource, Selection, Transaction, kinds,
};

use crate::build::targets;

/// Where blocks put in at `selection` go: the caret's place, or after
/// the last selected block, or after the table the selection is in.
pub(crate) fn insert_place(doc: &Document, selection: &Selection) -> Option<Selection> {
    if let Selection::Text { .. } = selection {
        return Some(selection.clone());
    }
    let after = targets(doc, selection).last().copied().or_else(|| selection.table())?;
    Some(Selection::caret(after, 0))
}

/// Whether block `id` is an empty paragraph, which what is put in at it
/// takes the place of.
pub(crate) fn is_blank(doc: &Document, id: BlockId) -> bool {
    doc.get(id).is_some_and(|block| {
        block.kind.is(kinds::PARAGRAPH) && block.content.is_empty() && block.children.is_empty()
    })
}

/// Puts `embed` in at the selection as a block of its own, as one undo
/// step: in place of an empty paragraph, otherwise after the block, with
/// a paragraph after it for the caret. A title or fallback past its
/// limit is cut. `None` when the document does not know the type, the
/// engine has no fitting name or the reference is too long
/// ([`Embed::fits`]).
pub fn insert_embed(
    doc: &Document,
    selection: &Selection,
    embed: &Embed,
    ids: &mut dyn IdSource,
) -> Option<Transaction> {
    if !embed.fits() || !doc.registry().is_known(&BlockKind::new(kinds::EMBED)) {
        return None;
    }
    let at = insert_place(doc, selection)?;
    crate::insert_block(doc, &at, kinds::EMBED, &embed.to_props(), ids)
}

/// Puts `button` in at the selection, as [`insert_embed`] puts an
/// embed. A label past its limit is cut. `None` when the document does
/// not know the type or [`button_fits`] says no.
pub fn insert_button(
    doc: &Document,
    selection: &Selection,
    button: &ActionButton,
    ids: &mut dyn IdSource,
) -> Option<Transaction> {
    if !button_fits(button) || !doc.registry().is_known(&BlockKind::new(kinds::BUTTON)) {
        return None;
    }
    let at = insert_place(doc, selection)?;
    crate::insert_block(doc, &at, kinds::BUTTON, &button.to_props(), ids)
}

/// Whether a button block can be made of `button`: its action has a
/// fitting name and its arguments are within a command's limits.
pub fn button_fits(button: &ActionButton) -> bool {
    button.fits() && crate::args_fit(&button.args)
}
