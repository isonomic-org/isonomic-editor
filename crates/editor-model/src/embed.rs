// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Embeds: a block that shows something another engine holds, such as
//! a grid or a board. The document keeps which engine, the app's
//! reference to the thing, and a title and plain text that stand for it
//! wherever it is not drawn. What is embedded stays with its engine.

use crate::{BlockRef, PropValue, Props, kinds, names};

/// The names of an embed block's properties.
pub const ENGINE: &str = "engine";
pub const REFERENCE: &str = "reference";
pub const TITLE: &str = "title";
pub const FALLBACK: &str = "fallback";
/// Its height in rows of text; none, or zero, is as tall as its view.
pub const HEIGHT: &str = "height";

/// The longest engine name, in bytes.
pub const MOST_ENGINE_BYTES: usize = names::MOST_NAME_BYTES;
/// The longest reference, in bytes.
pub const MOST_REFERENCE_BYTES: usize = 2048;
/// The longest title kept, in bytes.
pub const MOST_TITLE_BYTES: usize = 512;
/// The longest fallback text kept, in bytes.
pub const MOST_FALLBACK_BYTES: usize = 16 << 10;
/// The most rows an embed is made tall.
pub const MOST_ROWS: u16 = 200;

/// What an embed block says.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Embed {
    /// The engine that draws it, as `grid`: a segment or an app's name.
    pub engine: String,
    /// The app's own ID for what is shown. Only the app reads it.
    pub reference: String,
    pub title: String,
    /// Plain text for exports and for an editor with no view for it.
    pub fallback: String,
    /// Its height in rows of text; zero is as tall as its view.
    pub rows: u16,
}

/// The start of `text`, at most `most` bytes, cut on a character.
pub(crate) fn cut(text: &str, most: usize) -> &str {
    let mut end = text.len().min(most);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// Whether `name` can name an engine: one segment, or an app's name.
pub fn is_engine_name(name: &str) -> bool {
    names::is_segment(name) || names::is_app_name(name)
}

impl Embed {
    pub fn new(engine: impl Into<String>, reference: impl Into<String>) -> Self {
        Self { engine: engine.into(), reference: reference.into(), ..Self::default() }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    pub fn fallback(mut self, fallback: impl Into<String>) -> Self {
        self.fallback = fallback.into();
        self
    }

    pub fn rows(mut self, rows: u16) -> Self {
        self.rows = rows;
        self
    }

    /// What `block` says, if it is an embed. A property that does not
    /// fit its definition reads as empty.
    pub fn of(block: BlockRef<'_>) -> Option<Self> {
        if !block.block().kind.is(kinds::EMBED) {
            return None;
        }
        let text = |name| block.prop(name).and_then(PropValue::as_text).unwrap_or_default();
        let rows = block.prop(HEIGHT).and_then(PropValue::as_int).unwrap_or(0);
        Some(Self {
            engine: text(ENGINE).to_owned(),
            reference: text(REFERENCE).to_owned(),
            title: text(TITLE).to_owned(),
            fallback: text(FALLBACK).to_owned(),
            rows: rows.clamp(0, i64::from(MOST_ROWS)) as u16,
        })
    }

    /// Whether an embed block can be made of it: the engine's name is
    /// one ([`is_engine_name`]) and the reference is not too long. A long
    /// title or fallback is cut instead.
    pub fn fits(&self) -> bool {
        is_engine_name(&self.engine) && self.reference.len() <= MOST_REFERENCE_BYTES
    }

    /// The properties of its block: those that are not empty, the title
    /// and fallback cut to their limits.
    pub fn to_props(&self) -> Props {
        let texts = [
            (ENGINE, self.engine.as_str()),
            (REFERENCE, &self.reference),
            (TITLE, cut(&self.title, MOST_TITLE_BYTES)),
            (FALLBACK, cut(&self.fallback, MOST_FALLBACK_BYTES)),
        ];
        let mut props: Props = texts
            .into_iter()
            .filter(|(_, text)| !text.is_empty())
            .map(|(name, text)| (name.to_owned(), PropValue::Text(text.to_owned())))
            .collect();
        if self.rows > 0 {
            let rows = i64::from(self.rows.min(MOST_ROWS));
            props.insert(HEIGHT.to_owned(), PropValue::Int(rows));
        }
        props
    }

    /// The name to show for it: its title, or its engine's name.
    pub fn name(&self) -> &str {
        if self.title.trim().is_empty() { &self.engine } else { &self.title }
    }
}
