// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use editor_model::{
    BlockKind, Document, IdSource, InlineText, Intent, Op, PropValue, Props, Selection,
    Transaction, kinds,
};

use crate::build::{Builder, retype_props};

/// A typed prefix, the block it turns a paragraph into, and a property
/// to set on it.
type Rule = (&'static str, &'static str, Option<(&'static str, PropValue)>);

const RULES: &[Rule] = &[
    ("# ", kinds::HEADING, Some(("level", PropValue::Int(1)))),
    ("## ", kinds::HEADING, Some(("level", PropValue::Int(2)))),
    ("### ", kinds::HEADING, Some(("level", PropValue::Int(3)))),
    ("- ", kinds::BULLETED, None),
    ("* ", kinds::BULLETED, None),
    ("1. ", kinds::NUMBERED, None),
    ("[] ", kinds::TODO, Some(("checked", PropValue::Bool(false)))),
    ("[ ] ", kinds::TODO, Some(("checked", PropValue::Bool(false)))),
    ("[x] ", kinds::TODO, Some(("checked", PropValue::Bool(true)))),
    ("> ", kinds::QUOTE, None),
    ("```", kinds::CODE, None),
    ("---", kinds::DIVIDER, None),
    ("$$", kinds::EQUATION, None),
];

/// The most input rules a type has (B27).
pub const MOST_RULES: usize = 16;

/// The longest prefix an input rule has, in bytes.
pub const MOST_PREFIX_BYTES: usize = 16;

/// A typed prefix that turns a paragraph into a block of `kind` with
/// `props` (B24): an app's type gives its own through its spec.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct InputRule {
    pub prefix: String,
    pub kind: BlockKind,
    pub props: Props,
}

impl InputRule {
    pub fn new(prefix: impl Into<String>, kind: &str) -> Self {
        Self { prefix: prefix.into(), kind: BlockKind::new(kind), props: Props::new() }
    }

    pub fn prop(mut self, key: &str, value: impl Into<PropValue>) -> Self {
        self.props.insert(key.to_owned(), value.into());
        self
    }

    /// Whether the prefix may be a rule's: not empty, at most
    /// [`MOST_PREFIX_BYTES`], and clear of every standard rule's.
    pub fn prefix_fits(&self) -> bool {
        let standard = RULES.iter().any(|(prefix, ..)| self.overlaps(prefix));
        !self.prefix.is_empty() && self.prefix.len() <= MOST_PREFIX_BYTES && !standard
    }

    /// Whether this rule's prefix and `other` start one another, so
    /// that the one that fires first would hide the other: rules fire as
    /// soon as the text before the caret is a prefix.
    pub fn overlaps(&self, other: &str) -> bool {
        self.prefix.starts_with(other) || other.starts_with(self.prefix.as_str())
    }
}

/// As [`input_rule`], with an app's `rules` tried after the standard
/// ones. An app's rule fires in a paragraph whose text up to the caret
/// is the prefix: the prefix goes, the block takes the rule's type and
/// properties. A type without text takes it only when the prefix is all
/// the paragraph holds, and a paragraph follows it for the caret.
pub fn input_rule_with(
    doc: &Document,
    selection: &Selection,
    ids: &mut dyn IdSource,
    rules: &[InputRule],
) -> Option<Transaction> {
    if let Some(tx) = input_rule(doc, selection, ids) {
        return Some(tx);
    }
    let at = selection.head().filter(|_| selection.is_caret())?;
    let block = doc.get(at.block).filter(|block| block.kind.is(kinds::PARAGRAPH))?;
    let text = block.content.text();
    let typed = text.get(..at.offset)?;
    let rule = rules.iter().find(|rule| rule.prefix == typed)?;
    let registry = doc.registry();
    if !registry.is_known(&rule.kind) {
        return None;
    }
    let id = at.block;
    let mut build = Builder::new(doc);
    let mut caret = Selection::caret(id, 0);
    if registry.content(&rule.kind) == editor_model::ContentKind::None {
        if text.len() != typed.len() {
            return None;
        }
        build.push(Op::ReplaceText { id, range: 0..typed.len(), with: InlineText::new() })?;
        build.push(Op::SetKind { id, kind: rule.kind.clone() })?;
        retype_props(&mut build, id, &rule.props)?;
        caret = Selection::caret(build.paragraph_after(id, ids)?, 0);
    } else {
        build.push(Op::ReplaceText { id, range: 0..typed.len(), with: InlineText::new() })?;
        build.push(Op::SetKind { id, kind: rule.kind.clone() })?;
        retype_props(&mut build, id, &rule.props)?;
    }
    Some(Transaction { ops: build.ops, selection: Some(caret), intent: Intent::InputRule })
}

/// Call after text is typed. If the text before the caret is a known
/// prefix, returns the transaction that converts
/// the block. Each firing is its own undo step.
pub fn input_rule(
    doc: &Document,
    selection: &Selection,
    ids: &mut dyn IdSource,
) -> Option<Transaction> {
    if !selection.is_caret() {
        return None;
    }
    let at = selection.head()?;
    let block = doc.get(at.block)?;
    let text = block.content.text();
    let typed = text.get(..at.offset)?;
    let (prefix, kind, prop) = RULES.iter().find(|(prefix, ..)| *prefix == typed)?;
    // Rules fire in a paragraph; a list item may also turn into
    // another kind of list item.
    let lists = [kinds::BULLETED, kinds::NUMBERED, kinds::TODO];
    let relist = lists.iter().any(|list| block.kind.is(list)) && lists.contains(kind);
    if !(block.kind.is(kinds::PARAGRAPH) || relist) || block.kind.is(kind) {
        return None;
    }
    // An equation only where the document knows the type.
    if *kind == kinds::EQUATION && !doc.registry().is_known(&editor_model::BlockKind::new(kind)) {
        return None;
    }
    let id = at.block;
    let mut build = Builder::new(doc);
    let mut caret = Selection::caret(id, 0);
    if *kind == kinds::DIVIDER {
        if text.len() != prefix.len() {
            return None;
        }
        build.push(Op::SetKind { id, kind: editor_model::BlockKind::new(kind) })?;
        caret = Selection::caret(build.paragraph_after(id, ids)?, 0);
    } else {
        build.push(Op::ReplaceText { id, range: 0..prefix.len(), with: InlineText::new() })?;
        build.push(Op::SetKind { id, kind: editor_model::BlockKind::new(kind) })?;
        // The old type's properties go, as when a block is converted:
        // a to-do turned into a bulleted item keeps no `checked`.
        let props: Props =
            prop.iter().map(|(key, value)| ((*key).to_owned(), value.clone())).collect();
        retype_props(&mut build, id, &props)?;
    }
    Some(Transaction { ops: build.ops, selection: Some(caret), intent: Intent::InputRule })
}
