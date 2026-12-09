// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fitting imported text to the document's limits.

use editor_model::{BlockDraft, BlockId, Document, Limits, is_grapheme_boundary, prev_grapheme};

/// A document read from Markdown or plain text under given limits.
#[derive(Debug)]
pub struct Imported {
    /// The document, held to the limits it was read under.
    pub doc: Document,
    /// The blocks whose text was cut to the text limit, or that came
    /// in without a property nested past the limit on that
    /// ([`Limits::value_depth`]), in the order they were read.
    pub cut: Vec<BlockId>,
}

/// Cuts the draft's text to the text limit, on a grapheme boundary,
/// so that an over-long block is kept shortened rather than refused.
/// Whether it was cut.
pub(crate) fn fit(mut draft: BlockDraft, limits: &Limits) -> (BlockDraft, bool) {
    let text = draft.text.text();
    if text.len() <= limits.text_bytes {
        return (draft, false);
    }
    let mut end = limits.text_bytes;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    if !is_grapheme_boundary(text, end) {
        end = prev_grapheme(text, end);
    }
    draft.text = draft.text.slice(0..end);
    (draft, true)
}

#[cfg(test)]
mod tests {
    use editor_model::{BlockDraft, BlockId, InlineText, Limits, kinds};

    #[test]
    fn a_cut_inside_a_wide_character_keeps_every_whole_character_before_it() {
        let limits = Limits { text_bytes: 7, ..Limits::default() };
        let draft =
            BlockDraft::new(BlockId(1), kinds::PARAGRAPH).text(InlineText::plain("日日日日"));
        assert_eq!(super::fit(draft, &limits).0.text.text(), "日日");
    }
}
