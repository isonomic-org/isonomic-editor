// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The canonical form at the limits on nesting: whatever the model
//! holds, the writer writes and the reader reads back, on a small
//! stack; a value nested past the limit is left out on reading.

mod common;

use common::{read, registry, sound, wrap};
use editor_formats::{FormatError, from_json, from_markdown_with_limits, to_json, to_json_string};
use editor_model::{
    Atom, BlockDraft, BlockId, Document, InlineText, Limits, Marks, Op, PropValue, Props, SeqIds,
};

/// Lists nested `levels` deep, around a number.
fn deep(levels: usize) -> PropValue {
    (0..levels).fold(PropValue::Int(1), |value, _| PropValue::List(vec![value]))
}

/// A block with a property, a tune and an atom attribute each nested
/// `levels` deep.
fn block(id: u128, levels: usize) -> BlockDraft {
    let attrs = Props::from([("deep".to_owned(), deep(levels))]);
    let mut text = InlineText::plain("ab");
    let atom = InlineText::atom(Atom { kind: "mention".into(), attrs }, Marks::default());
    text.replace(1..1, &atom).unwrap();
    let mut block = BlockDraft::new(BlockId(id), "paragraph").text(text).prop("deep", deep(levels));
    block.tunes.insert("deep".into(), deep(levels));
    block
}

/// The deepest document the reader makes room for: 128 levels of
/// blocks, each holding values nested as deep as the default limit.
fn deepest() -> (Document, Limits) {
    let limits = Limits { depth: 128, ..Limits::default() };
    let mut doc = Document::with_limits(registry(), limits.clone());
    let mut parent = None;
    for n in 1..=128u128 {
        let block = block(n, limits.value_depth);
        doc.apply(&Op::InsertBlock { parent, index: 0, block }).unwrap();
        parent = Some(BlockId(n));
    }
    (doc, limits)
}

/// Runs `work` on a thread with a 2 MiB stack.
fn small_stack<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    let thread = std::thread::Builder::new().stack_size(2 << 20);
    thread.spawn(work).unwrap().join().unwrap()
}

#[test]
fn the_deepest_document_writes_and_reads_back_on_a_small_stack() {
    let (compact, pretty, limits) = small_stack(|| {
        let (doc, limits) = deepest();
        (to_json(&doc).to_string(), to_json_string(&doc), limits)
    });
    // Indented, the document is past the default size limit on input.
    let roomy = Limits { paste_bytes: usize::MAX, ..limits.clone() };
    for (text, limits) in [(compact, limits.clone()), (pretty, roomy)] {
        let back = small_stack(move || {
            let back = from_json(&text, registry(), limits).unwrap();
            (back.len(), to_json_string(&back) == to_json_string(&deepest().0))
        });
        assert_eq!(back, (128, true));
    }
    // Deeper than that is past what the reader makes room for.
    let deeper = format!(r#"{{"format":"isonomic.doc/1","blocks":[{}]}}"#, "[".repeat(400));
    assert!(matches!(from_json(&deeper, registry(), limits), Err(FormatError::Syntax(_))));
}

#[test]
fn a_value_nested_past_the_limit_is_left_out_and_the_block_kept() {
    let deep = format!("{}1{}", "[".repeat(65), "]".repeat(65));
    let ok = format!("{}1{}", "[".repeat(64), "]".repeat(64));
    let input = wrap(&format!(
        r#"{{"id":"1","type":"paragraph","props":{{"deep":{deep},"ok":{ok}}},
             "tunes":{{"deep":{deep}}},
             "content":{{"text":"a￼b","atoms":[{{"at":1,"kind":"mention",
               "attrs":{{"deep":{deep},"name":"ada"}}}}]}},
             "children":[{{"id":"2","type":"paragraph","content":{{"text":"kept"}}}}]}}"#
    ));
    let doc = read(&input).unwrap();
    let held = doc.get(BlockId(1)).unwrap();
    assert_eq!(held.props.keys().collect::<Vec<_>>(), ["ok"]);
    assert!(held.tunes.is_empty());
    assert_eq!(held.content.text(), "a\u{fffc}b");
    assert_eq!(doc.over_limit(BlockId(1)), Some("value nesting"));
    assert_eq!(doc.get(BlockId(2)).unwrap().content.text(), "kept");
    assert_eq!(doc.over_limit(BlockId(2)), None);
    sound(&doc);
    // The same bytes always read the same.
    assert_eq!(to_json_string(&read(&input).unwrap()), to_json_string(&doc));
    // Under a lower limit, less comes in.
    let low = Limits { value_depth: 10, ..Limits::default() };
    let doc = from_json(&input, registry(), low).unwrap();
    assert!(doc.get(BlockId(1)).unwrap().props.is_empty());
}

#[test]
fn a_block_carried_in_markdown_loses_only_the_value_too_deep() {
    let deep = format!("{}1{}", "[".repeat(80), "]".repeat(80));
    let body = format!(
        r#"{{"id":"7","type":"paragraph","props":{{"deep":{deep},"ok":1}},"content":{{"text":"carried"}}}}"#
    );
    let markdown = format!("```isonomic:paragraph\n{body}\n```\n");
    let read =
        from_markdown_with_limits(&markdown, registry(), &mut SeqIds::new(100), Limits::default())
            .unwrap();
    let id = read.doc.root()[0];
    let held = read.doc.get(id).unwrap();
    assert_eq!(held.content.text(), "carried");
    assert_eq!(held.props.keys().collect::<Vec<_>>(), ["ok"]);
    assert_eq!(read.cut, [id]);
}
