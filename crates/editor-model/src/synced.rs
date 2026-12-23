// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Synced blocks: a block that shows a document of its own, the same in
//! every place it is put. The page keeps the shared document's ID and a
//! copy of its start for where it is not loaded.

use crate::embed::cut;
use crate::{BlockRef, PropValue, Props, kinds};

/// The names of a synced block's properties.
pub const SHARED: &str = "shared";
pub const FALLBACK: &str = "fallback";

/// The longest ID of a shared document, in bytes.
pub const MOST_SHARED_BYTES: usize = 256;
/// The most bytes of the copy kept in the page.
pub const MOST_FALLBACK_BYTES: usize = 64 << 10;

/// What a synced block says.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Synced {
    /// The app's ID for the shared document.
    pub shared: String,
    /// The start of its content as canonical JSON; empty for none.
    pub fallback: String,
}

/// Whether `id` can be a shared document's.
pub fn is_shared_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= MOST_SHARED_BYTES
}

impl Synced {
    pub fn new(shared: impl Into<String>, fallback: impl Into<String>) -> Self {
        Self { shared: shared.into(), fallback: fallback.into() }
    }

    /// What `block` says, if it is a synced block. A property that does
    /// not fit its definition reads as empty.
    pub fn of(block: BlockRef<'_>) -> Option<Self> {
        if !block.block().kind.is(kinds::SYNCED) {
            return None;
        }
        let text = |name| block.prop(name).and_then(PropValue::as_text).unwrap_or_default();
        Some(Self::new(text(SHARED), text(FALLBACK)))
    }

    /// The properties of its block. A copy past its limit is left out:
    /// cut, it could not be read.
    pub fn to_props(&self) -> Props {
        let mut props = Props::new();
        let shared = cut(&self.shared, MOST_SHARED_BYTES);
        props.insert(SHARED.to_owned(), PropValue::Text(shared.to_owned()));
        if !self.fallback.is_empty() && self.fallback.len() <= MOST_FALLBACK_BYTES {
            props.insert(FALLBACK.to_owned(), PropValue::Text(self.fallback.clone()));
        }
        props
    }
}
