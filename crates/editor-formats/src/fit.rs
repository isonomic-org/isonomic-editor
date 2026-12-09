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
    if !is_grapheme_boundary(text, end) {
        end = prev_grapheme(text, end);
    }
    draft.text = draft.text.slice(0..end);
    draft
}
