// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Equations in Markdown: a block as a fence in the language `math`, an
//! inline equation as a code span between dollar signs.

use crate::markdown::{code_span, fence_for};

/// An equation block's source in a math fence, indented by `pad`.
pub(crate) fn equation_block(text: &str, pad: &str, out: &mut String) {
    let fence = fence_for(text);
    out.push_str(&format!("{pad}{fence}math\n"));
    for line in text.split('\n') {
        out.push_str(&format!("{pad}{line}\n"));
    }
    out.push_str(&format!("{pad}{fence}\n\n"));
}

/// An inline equation: its source as a code span between dollar signs.
pub(crate) fn inline_equation(tex: &str, out: &mut String) {
    out.push('$');
    code_span(tex, out);
    out.push('$');
}

/// Escapes a dollar sign at either end of written text, where it could
/// meet a code span and read as an inline equation.
pub(crate) fn escape_dollars(out: &mut String) {
    if out.ends_with('$') {
        out.insert(out.len() - 1, '\\');
    }
    if out.starts_with('$') {
        out.insert(0, '\\');
    }
}
