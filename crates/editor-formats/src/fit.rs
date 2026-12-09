// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fitting imported text to the document's limits.

use editor_model::{BlockDraft, Limits, is_grapheme_boundary, prev_grapheme};

/// Cuts the draft's text to the text limit, on a grapheme boundary,
/// so that an over-long block is kept shortened rather than refused.
pub(crate) fn fit(mut draft: BlockDraft, limits: &Limits) -> BlockDraft {
    let text = draft.text.text();
    if text.len() <= limits.text_bytes {
        return draft;
    }
    let mut end = limits.text_bytes;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    if !is_grapheme_boundary(text, end) {
        end = prev_grapheme(text, end);
    }
    draft.text = draft.text.slice(0..end);
    draft
}

#[cfg(test)]
mod tests {
    use editor_model::{BlockDraft, BlockId, InlineText, Limits, kinds};

    #[test]
    fn a_cut_inside_a_wide_character_keeps_every_whole_character_before_it() {
        let limits = Limits { text_bytes: 7, ..Limits::default() };
        let draft =
            BlockDraft::new(BlockId(1), kinds::PARAGRAPH).text(InlineText::plain("日日日日"));
        assert_eq!(super::fit(draft, &limits).text.text(), "日日");
    }
}
