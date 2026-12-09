// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Text attributes written by another replica that this editor would
//! never write itself, over characters wider than one byte.

use std::sync::Arc;

use editor_model::*;
use editor_store::Store;
use loro::{Container, LoroDoc, LoroText, LoroValue, TreeParentId, ValueOrContainer};

fn registry() -> Arc<Registry> {
    let mut registry = Registry::new();
    registry
        .register(BlockSchema::new(kinds::PARAGRAPH, ContentKind::Inline, ChildPolicy::Any))
        .unwrap();
    Arc::new(registry)
}

fn tx(ops: Vec<Op>) -> Transaction {
    Transaction { ops, selection: None, intent: Intent::Command }
}

fn inline(store: &Store, id: BlockId) -> InlineText {
    store.snapshot().get(id).unwrap().content.to_inline()
}

/// The first block's text in a replica that is not an editor.
fn first_text(doc: &LoroDoc) -> LoroText {
    let tree = doc.get_tree("blocks");
    let node = tree.children(TreeParentId::Root).unwrap()[0];
    match tree.get_meta(node).unwrap().get("text") {
        Some(ValueOrContainer::Container(Container::Text(text))) => text,
        _ => panic!("no text"),
    }
}

#[test]
fn malformed_attributes_from_a_peer_degrade_to_text() {
    let body = "漢字\u{FFFC}👍🏽é\u{FFFC}한";
    let mut store = Store::new(registry(), 1);
    let a = store.ids().next_id();
    let block = BlockDraft::new(a, kinds::PARAGRAPH).text(InlineText::plain(body));
    store.apply(&tx(vec![Op::InsertBlock { parent: None, index: 0, block }]), None).unwrap();

    let other = LoroDoc::new();
    other.set_peer_id(7).unwrap();
    other.config_default_text_style(Some(loro::StyleConfig { expand: loro::ExpandType::None }));
    other.import(&store.export_snapshot().unwrap()).unwrap();
    let text = first_text(&other);
    let atom = |kind: &str| {
        let mut map = std::collections::HashMap::new();
        map.insert("kind".to_owned(), LoroValue::from(kind));
        LoroValue::from(map)
    };
    let empty: std::collections::HashMap<String, LoroValue> = std::collections::HashMap::new();
    // An atom over ordinary text, and over a placeholder and its neighbour.
    text.mark_utf8(0..3, "atom", atom("mention")).unwrap();
    text.mark_utf8(6..17, "atom", atom("date")).unwrap();
    // An atom with no kind, and one that is not a map, on a placeholder.
    text.mark_utf8(19..22, "atom", LoroValue::from(empty)).unwrap();
    text.mark_utf8(19..22, "atom", true).unwrap();
    // Marks with the wrong type of value, and one this editor does not know.
    text.mark_utf8(3..9, "bold", "yes").unwrap();
    text.mark_utf8(0..6, "link", true).unwrap();
    text.mark_utf8(0..25, "blink", true).unwrap();
    // One well-formed mark among them.
    text.mark_utf8(17..25, "italic", true).unwrap();
    other.commit();

    store.import(&other.export(loro::ExportMode::all_updates()).unwrap()).unwrap();
    let got = inline(&store, a);
    assert_eq!(got.text(), body);
    // Only a placeholder that stands alone under a well-formed atom is one.
    let atoms: Vec<_> = got.spans().filter(|(_, run)| run.atom.is_some()).collect();
    assert_eq!(atoms.len(), 1, "{got:?}");
    assert_eq!(atoms[0].0, 6..9);
    assert_eq!(atoms[0].1.atom.as_ref().unwrap().kind, "date");
    assert_eq!(got.runs().iter().map(|run| run.len).sum::<usize>(), body.len());
    for kind in [MarkKind::Bold, MarkKind::Link] {
        assert!(got.runs().iter().all(|run| !run.marks.has(kind)), "{got:?}");
    }
    assert!(got.range_has(17..25, MarkKind::Italic) && !got.range_has(0..17, MarkKind::Italic));

    // The block still takes edits at byte offsets, and a fresh replica agrees.
    let mut oracle = got;
    let edits = [
        Op::ReplaceText { id: a, range: 3..3, with: InlineText::plain("é") },
        Op::AddMark { id: a, range: 0..8, mark: Mark::Bold },
        Op::RemoveMark { id: a, range: 5..27, kind: MarkKind::Italic },
        Op::ReplaceText {
            id: a,
            range: 8..11,
            with: InlineText::atom(
                Atom { kind: "mention".into(), attrs: Props::new() },
                Marks::default(),
            ),
        },
        Op::ReplaceText { id: a, range: 0..5, with: InlineText::new() },
    ];
    for op in edits {
        match &op {
            Op::ReplaceText { range, with, .. } => oracle.replace(range.clone(), with).unwrap(),
            Op::AddMark { range, mark, .. } => oracle.add_mark(range.clone(), mark).unwrap(),
            Op::RemoveMark { range, kind, .. } => oracle.remove_mark(range.clone(), *kind).unwrap(),
            _ => unreachable!(),
        }
        let shown = format!("{op:?}");
        store.apply(&tx(vec![op]), None).unwrap();
        assert_eq!(inline(&store, a), oracle, "after {shown}");
    }
    let reopened = Store::open(registry(), 9, &store.export_snapshot().unwrap()).unwrap();
    assert_eq!(inline(&reopened, a), oracle);
}
