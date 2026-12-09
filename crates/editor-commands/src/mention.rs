// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Mentions (B29): typing `@` opens the mention menu, what is typed
//! after it is the query, and a choice replaces both with an inline
//! atom that keeps the mention's kind, ID and label. The label is
//! saved, so exports and an editor with no host still show it.

use editor_model::{
    Atom, ContentKind, Document, InlineText, Intent, Position, PropValue, Props, Selection,
    Transaction,
};

use crate::build::{floor_grapheme, replace_op};

/// The character that opens the mention menu.
pub const MENTION_TRIGGER: char = '@';

/// The kind of the inline atom a mention is.
pub const MENTION_ATOM: &str = "mention";

/// The longest label a mention keeps, in bytes (B27).
pub const MOST_LABEL_BYTES: usize = 256;

/// The longest query the menu follows before it closes.
const LONGEST_QUERY: usize = 40;

fn caret(selection: &Selection) -> Option<Position> {
    if selection.is_caret() { selection.head() } else { None }
}

/// Call after `@` is typed. Where the trigger sits, if it opens the
/// menu: in rich text outside code, at the start or after white space
/// (so an address such as `a@b` does not open it).
pub fn mention_trigger(doc: &Document, selection: &Selection) -> Option<Position> {
    let at = caret(selection)?;
    let block = doc.get(at.block)?;
    let registry = doc.registry();
    if !registry.is_known(&block.kind) || registry.content(&block.kind) != ContentKind::Inline {
        return None;
    }
    let editor_model::Content::Inline(text) = &block.content else { return None };
    let before = text.text().get(..at.offset)?;
    let mut typed = before.chars().rev();
    if typed.next() != Some(MENTION_TRIGGER) || typed.next().is_some_and(|c| !c.is_whitespace()) {
        return None;
    }
    let from = at.offset - MENTION_TRIGGER.len_utf8();
    if text.marks_at(at.offset).code {
        return None;
    }
    Some(Position::new(at.block, from))
}

/// What has been typed after the trigger at `from`, or `None` when the
/// menu should close: the caret left the text after the trigger, the
/// trigger is gone, or the query ran on too long or into a line break.
pub fn mention_query(doc: &Document, selection: &Selection, from: Position) -> Option<String> {
    let at = caret(selection)?;
    let text = doc.get(from.block)?.content.text();
    let start = from.offset + MENTION_TRIGGER.len_utf8();
    let trigger = text.get(from.offset..)?.starts_with(MENTION_TRIGGER);
    if at.block != from.block || at.offset < start || !trigger {
        return None;
    }
    let query = text.get(start..at.offset)?;
    (query.chars().count() <= LONGEST_QUERY && !query.contains('\n')).then(|| query.to_owned())
}

/// `text` cut to at most `most` bytes, on a grapheme boundary.
pub fn cut_to(text: &str, most: usize) -> String {
    if text.len() <= most {
        return text.to_owned();
    }
    let mut end = most;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..floor_grapheme(text, end)].to_owned()
}

/// The atom for a mention of `id` of `kind`, labelled `label` (cut to
/// its limit).
pub fn mention_atom(kind: &str, id: &str, label: &str) -> Atom {
    let text = |value: &str| PropValue::Text(value.to_owned());
    let attrs = Props::from([
        ("kind".to_owned(), text(kind)),
        ("id".to_owned(), text(id)),
        ("label".to_owned(), text(&cut_to(label, MOST_LABEL_BYTES))),
    ]);
    Atom { kind: MENTION_ATOM.to_owned(), attrs }
}

/// The kind, ID and label of a mention atom.
pub fn mention_of(atom: &Atom) -> Option<(&str, &str, &str)> {
    let text = |key: &str| atom.attrs.get(key).and_then(PropValue::as_text);
    if atom.kind != MENTION_ATOM {
        return None;
    }
    Some((text("kind")?, text("id")?, text("label").unwrap_or_default()))
}

/// Replaces the trigger at `from` and the query after it, up to the
/// caret, with `atom` and a space, the caret after them. One undo step.
pub fn insert_mention(
    doc: &Document,
    selection: &Selection,
    from: Position,
    atom: Atom,
) -> Option<Transaction> {
    mention_query(doc, selection, from)?;
    let at = caret(selection)?;
    let editor_model::Content::Inline(text) = &doc.get(from.block)?.content else { return None };
    let marks = text.marks_at(from.offset + MENTION_TRIGGER.len_utf8());
    let mut with = InlineText::atom(atom, marks.clone());
    with.append(&InlineText::styled(" ", marks));
    let end = from.offset + with.len();
    let op = replace_op(doc, from.block, from.offset..at.offset, with)?;
    let tx = Transaction::new(Intent::Command).select(Selection::caret(from.block, end));
    Some(tx.op(op))
}
