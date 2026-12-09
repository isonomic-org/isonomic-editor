// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! How an app's block types are written for people (B25): a type's own
//! readable Markdown, HTML and plain text. No format needs them: the
//! lossless forms never call app code, and a form that panics, gives
//! nothing or gives more than the text limit is replaced by the default
//! one.

use std::collections::HashMap;
use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use editor_model::{BlockId, BlockKind, BlockRef, Document};

/// The most bytes one block's form gives: the text limit. More is
/// dropped and the default form written.
pub const MOST_FORM_BYTES: usize = 1 << 20;

/// A block type's readable forms. Each gives one block's worth, without
/// its children, which the editor writes after it; `None` keeps the
/// default form. Pure: the same block gives the same text.
pub trait Forms: Send + Sync + 'static {
    /// Markdown for people, written in [`MarkdownMode::Readable`]. Not
    /// read back as the block.
    fn markdown(&self, _block: BlockRef<'_>) -> Option<String> {
        None
    }

    /// Markup for the block. It passes the same allow-list as any HTML
    /// the editor writes from elsewhere ([`crate::sanitize_html`]).
    fn html(&self, _block: BlockRef<'_>) -> Option<String> {
        None
    }

    fn plain(&self, _block: BlockRef<'_>) -> Option<String> {
        None
    }
}

/// How Markdown is written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MarkdownMode {
    /// Every block reads back as itself: an app's block as its type's
    /// tagged fence. What a saved file and the editor's Markdown give.
    #[default]
    Lossless,
    /// For people and other apps: an app's block through its type's
    /// [`Forms::markdown`] where it has one. Not read back as the block.
    Readable,
}

/// The forms of an app's types, by type. Cheap to clone.
#[derive(Clone, Default)]
pub struct FormSet {
    by_kind: Arc<HashMap<BlockKind, Arc<dyn Forms>>>,
}

impl fmt::Debug for FormSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut kinds: Vec<&str> = self.by_kind.keys().map(BlockKind::as_str).collect();
        kinds.sort_unstable();
        f.debug_struct("FormSet").field("types", &kinds).finish()
    }
}

/// Which of a type's forms to ask for.
#[derive(Clone, Copy)]
pub(crate) enum Form {
    Markdown,
    Html,
    Plain,
}

impl FormSet {
    pub fn new(forms: Vec<(BlockKind, Arc<dyn Forms>)>) -> Self {
        Self { by_kind: Arc::new(forms.into_iter().collect()) }
    }

    pub fn is_empty(&self) -> bool {
        self.by_kind.is_empty()
    }

    /// What block `id`'s type gives as `form`, or `None` for the
    /// default form: no forms for the type, none given, more than
    /// [`MOST_FORM_BYTES`], or a panic.
    pub(crate) fn give(&self, doc: &Document, id: BlockId, form: Form) -> Option<String> {
        let block = doc.get(id)?;
        let forms = self.by_kind.get(&block.kind)?;
        let block = doc.block_ref(id)?;
        let given = catch_unwind(AssertUnwindSafe(|| match form {
            Form::Markdown => forms.markdown(block),
            Form::Html => forms.html(block),
            Form::Plain => forms.plain(block),
        }));
        given.ok().flatten().filter(|text| !text.trim().is_empty() && text.len() <= MOST_FORM_BYTES)
    }
}
