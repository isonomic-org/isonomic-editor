// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Inline equations: an atom holding the equation's TeX source.

use crate::{Atom, PropValue, Props};

/// The kind of an inline equation's atom.
pub const EQUATION_ATOM: &str = "equation";
/// The attribute holding its TeX source.
pub const TEX_KEY: &str = "tex";
/// The longest source an inline equation is made with, in bytes.
pub const MOST_TEX_BYTES: usize = 4096;

/// The atom of an inline equation with `tex` as its source.
pub fn equation_atom(tex: &str) -> Atom {
    let attrs = Props::from([(TEX_KEY.to_owned(), PropValue::Text(tex.to_owned()))]);
    Atom { kind: EQUATION_ATOM.to_owned(), attrs }
}

/// The source of an inline equation's atom; `None` for any other atom.
/// An equation whose source is missing or not text has an empty one.
pub fn equation_of(atom: &Atom) -> Option<&str> {
    (atom.kind == EQUATION_ATOM)
        .then(|| atom.attrs.get(TEX_KEY).and_then(PropValue::as_text).unwrap_or_default())
}
