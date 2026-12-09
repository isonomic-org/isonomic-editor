// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the canonical JSON reader's tests share: a small registry,
//! shorthand for reading, and the check every read document passes.
#![allow(dead_code)]

use std::sync::Arc;

use editor_formats::{FormatError, from_json, to_json_string};
use editor_model::{
    BlockId, BlockSchema, ChildPolicy, Content, ContentKind, Document, InlineText, Limits,
    Registry, kinds,
};

pub fn registry() -> Arc<Registry> {
    let mut registry = Registry::new();
    registry
        .register(BlockSchema::new(kinds::PARAGRAPH, ContentKind::Inline, ChildPolicy::Any))
        .unwrap();
    registry
        .register(BlockSchema::new(kinds::CODE, ContentKind::Plain, ChildPolicy::None))
        .unwrap();
    registry
        .register(BlockSchema::new(kinds::DIVIDER, ContentKind::None, ChildPolicy::None))
        .unwrap();
    Arc::new(registry)
}

pub fn read_with(text: &str, limits: Limits) -> Result<Document, FormatError> {
    from_json(text, registry(), limits)
}

pub fn read(text: &str) -> Result<Document, FormatError> {
    read_with(text, Limits::default())
}

pub fn wrap(blocks: &str) -> String {
    format!(r#"{{"format":"isonomic.doc/1","blocks":[{blocks}]}}"#)
}

pub fn ids(doc: &Document) -> Vec<u128> {
    doc.flat().iter().map(|id| id.0).collect()
}

pub fn inline(doc: &Document, id: u128) -> InlineText {
    doc.get(BlockId(id)).unwrap().content.to_inline()
}

/// The tree is sound, and writing it and reading it back changes
/// nothing: the least a reader's output must satisfy.
pub fn sound(doc: &Document) {
    let flat = doc.flat();
    assert_eq!(flat.len(), doc.len());
    let mut seen = flat.clone();
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), flat.len(), "an ID appears twice");
    for id in &flat {
        let block = doc.get(*id).unwrap();
        assert!(doc.depth(*id) <= doc.limits().depth);
        assert!(block.content.len() <= doc.limits().text_bytes);
        assert!(block.props.len() <= doc.limits().props);
        assert!(block.tunes.len() <= doc.limits().props);
        for child in &block.children {
            assert_eq!(doc.parent(*child), Some(*id));
        }
        if let Content::Inline(text) = &block.content {
            assert!(text.runs().len() <= doc.limits().runs);
            assert_eq!(text.runs().iter().map(|run| run.len).sum::<usize>(), text.len());
            InlineText::from_runs(text.text().to_owned(), text.runs().to_vec()).unwrap();
        }
    }
    let text = to_json_string(doc);
    let back = from_json(&text, doc.registry().clone(), doc.limits().clone()).unwrap();
    assert_eq!(back.flat(), flat);
    for id in flat {
        assert_eq!(back.get(id), doc.get(id));
    }
    assert_eq!(to_json_string(&back), text);
}
