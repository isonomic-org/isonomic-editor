// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The canonical JSON reader on hostile structure: what is malformed
//! is refused, what repeats an ID or passes a limit is left out, and
//! what comes back is always a document the writer reads again.

mod common;

use common::{ids, read, read_with, registry, sound, wrap};
use editor_formats::{FormatError, from_json, to_json, to_json_string};
use editor_model::{BlockDraft, BlockId, Content, Document, InlineText, Limits, Op, PropValue};

#[test]
fn what_is_not_a_document_is_refused() {
    for (input, why) in [
        ("", "empty"),
        ("   ", "blank"),
        ("\u{feff}{\"format\":\"isonomic.doc/1\",\"blocks\":[]}", "byte order mark"),
        ("{\"format\":\"isonomic.doc/1\",\"blocks\":[]} x", "trailing text"),
        ("{\"format\":\"isonomic.doc/1\",\"blocks\":[]}{}", "two values"),
        ("{\"format\":\"isonomic.doc/1\"}", "no blocks"),
        ("{\"format\":\"isonomic.doc/1\",\"blocks\":{}}", "blocks is an object"),
        ("{\"format\":\"isonomic.doc/1\",\"blocks\":null}", "blocks is null"),
        ("{\"format\":\"isonomic.doc/1\",\"blocks\":\"[]\"}", "blocks is text"),
    ] {
        assert!(matches!(read(input), Err(FormatError::Syntax(_))), "{why}");
    }
    for (input, why) in [
        ("null", "null"),
        ("[]", "an array"),
        ("7", "a number"),
        ("\"isonomic.doc/1\"", "a string"),
        ("{}", "no format"),
        ("{\"blocks\":[]}", "blocks only"),
        ("{\"format\":null,\"blocks\":[]}", "null format"),
        ("{\"format\":[\"isonomic.doc/1\"],\"blocks\":[]}", "format in a list"),
        ("{\"format\":\"isonomic.doc/2\",\"blocks\":[]}", "a later version"),
        ("{\"format\":\"ISONOMIC.DOC/1\",\"blocks\":[]}", "wrong case"),
        ("{\"format\":\"isonomic.doc/1 \",\"blocks\":[]}", "padded"),
        ("{\"Format\":\"isonomic.doc/1\",\"blocks\":[]}", "wrong key case"),
    ] {
        assert!(matches!(read(input), Err(FormatError::Unsupported(_))), "{why}");
    }
    assert_eq!(
        read("{\"format\":\"x/9\",\"blocks\":[]}").unwrap_err(),
        FormatError::Unsupported("x/9".into())
    );
    assert_eq!(read("{}").unwrap_err().to_string(), "unsupported document: no format");
}

#[test]
fn the_size_limit_is_inclusive_and_checked_before_parsing() {
    let empty = wrap("");
    let exact = Limits { paste_bytes: empty.len(), ..Limits::default() };
    assert!(read_with(&empty, exact).unwrap().is_empty());
    let short = Limits { paste_bytes: empty.len() - 1, ..Limits::default() };
    assert_eq!(read_with(&empty, short.clone()).unwrap_err(), FormatError::TooLarge);
    // Too large wins over malformed: nothing is parsed first.
    let junk = "{".repeat(empty.len());
    assert_eq!(read_with(&junk, short).unwrap_err(), FormatError::TooLarge);
    let none = Limits { paste_bytes: 0, ..Limits::default() };
    assert!(matches!(read_with("", none), Err(FormatError::Syntax(_))));
}

#[test]
fn a_block_without_a_usable_id_or_type_refuses_the_document() {
    for (block, why) in [
        (r#"{"type":"paragraph"}"#, "no id"),
        (r#"{"id":1,"type":"paragraph"}"#, "numeric id"),
        (r#"{"id":null,"type":"paragraph"}"#, "null id"),
        (r#"{"id":"","type":"paragraph"}"#, "empty id"),
        (r#"{"id":"xyz","type":"paragraph"}"#, "not hex"),
        (r#"{"id":"+1","type":"paragraph"}"#, "signed"),
        (r#"{"id":" 1","type":"paragraph"}"#, "padded"),
        (r#"{"id":"0x1","type":"paragraph"}"#, "prefixed"),
        (r#"{"id":"100000000000000000000000000000000","type":"paragraph"}"#, "33 digits"),
        (r#"{"id":"1"}"#, "no type"),
        (r#"{"id":"1","type":7}"#, "numeric type"),
        (r#"{"id":"1","type":null}"#, "null type"),
        (r#"7"#, "a number for a block"),
        (r#"null"#, "null for a block"),
        (r#"[]"#, "a list for a block"),
        (r#""1""#, "a string for a block"),
    ] {
        assert!(matches!(read(&wrap(block)), Err(FormatError::Syntax(_))), "{why}");
        // The same holds for a child, however deep, and after good blocks.
        let nested = format!(
            r#"{{"id":"a","type":"paragraph"}},{{"id":"b","type":"paragraph","children":[{block}]}}"#
        );
        assert!(matches!(read(&wrap(&nested)), Err(FormatError::Syntax(_))), "nested: {why}");
    }
}

#[test]
fn ids_are_hexadecimal_in_either_case_up_to_128_bits() {
    let doc = read(&wrap(
        r#"{"id":"0","type":"paragraph"},{"id":"FF","type":"paragraph"},
           {"id":"ffffffffffffffffffffffffffffffff","type":"paragraph"},
           {"id":"00000000000000000000000000000010","type":"paragraph"}"#,
    ))
    .unwrap();
    assert_eq!(ids(&doc), [0, 255, u128::MAX, 16]);
    sound(&doc);
    assert!(to_json_string(&doc).contains("\"000000000000000000000000000000ff\""));
}

#[test]
fn a_repeated_id_keeps_the_first_block_and_drops_the_twin_with_its_children() {
    // Same ID spelled three ways, at the top, as a child of itself,
    // and deeper; the twin's own children go with it.
    let doc = read(&wrap(
        r#"{"id":"a","type":"paragraph","content":{"text":"first"},"children":[
              {"id":"A","type":"paragraph","content":{"text":"self"},"children":[
                  {"id":"c","type":"paragraph","content":{"text":"lost"}}]},
              {"id":"b","type":"paragraph","content":{"text":"kept"}}]},
           {"id":"0a","type":"paragraph","content":{"text":"twin"},"children":[
              {"id":"d","type":"paragraph"}]},
           {"id":"e","type":"paragraph","children":[
              {"id":"b","type":"paragraph","content":{"text":"late"}},
              {"id":"e","type":"paragraph"}]}"#,
    ))
    .unwrap();
    assert_eq!(ids(&doc), [0xa, 0xb, 0xe]);
    assert_eq!(doc.get(BlockId(0xa)).unwrap().content.text(), "first");
    assert_eq!(doc.get(BlockId(0xb)).unwrap().content.text(), "kept");
    assert_eq!(doc.parent(BlockId(0xb)), Some(BlockId(0xa)));
    assert!(doc.children(Some(BlockId(0xe))).is_empty());
    sound(&doc);
}

#[test]
fn an_id_freed_by_a_skipped_block_can_be_used_by_a_later_one() {
    let limits = Limits { text_bytes: 3, ..Limits::default() };
    let doc = read_with(
        &wrap(
            r#"{"id":"1","type":"paragraph","content":{"text":"long"}},
               {"id":"1","type":"paragraph","content":{"text":"ok"}}"#,
        ),
        limits,
    )
    .unwrap();
    assert_eq!(ids(&doc), [1]);
    assert_eq!(doc.get(BlockId(1)).unwrap().content.text(), "ok");
    sound(&doc);
}

#[test]
fn props_of_the_wrong_shape_read_as_none_and_every_json_value_is_a_prop() {
    for bad in ["null", "7", "\"x\"", "[1,2]", "true"] {
        let doc =
            read(&wrap(&format!(r#"{{"id":"1","type":"paragraph","props":{bad},"tunes":{bad}}}"#)))
                .unwrap();
        let block = doc.get(BlockId(1)).unwrap();
        assert!(block.props.is_empty() && block.tunes.is_empty(), "{bad}");
        sound(&doc);
    }
    let doc = read(&wrap(
        r#"{"id":"1","type":"heading","props":{"level":"three","n":null,"b":true,"i":-9223372036854775808,
            "big":18446744073709551615,"f":1.0,"e":1e400000,"l":[1,"a",[null]],"m":{"k":{"k":[]}},"":""},
            "tunes":{"align":7}}"#,
    ));
    // A number too large for any numeric type is malformed.
    assert!(matches!(doc, Err(FormatError::Syntax(_))));
    let doc = read(&wrap(
        r#"{"id":"1","type":"heading","props":{"level":"three","n":null,"b":true,"i":-9223372036854775808,
            "big":18446744073709551615,"f":1.0,"l":[1,"a",[null]],"m":{"k":{"k":[]}},"":""},
            "tunes":{"align":7}}"#,
    ))
    .unwrap();
    let props = &doc.get(BlockId(1)).unwrap().props;
    assert_eq!(props.get("level"), Some(&PropValue::Text("three".into())));
    assert_eq!(props.get("n"), Some(&PropValue::Null));
    assert_eq!(props.get("b"), Some(&PropValue::Bool(true)));
    assert_eq!(props.get("i"), Some(&PropValue::Int(i64::MIN)));
    assert_eq!(props.get("big"), Some(&PropValue::Float(18446744073709551615.0)));
    assert_eq!(props.get("f"), Some(&PropValue::Float(1.0)));
    assert_eq!(props.get(""), Some(&PropValue::Text(String::new())));
    assert_eq!(props.len(), 9);
    sound(&doc);
}

#[test]
fn a_repeated_key_takes_its_last_value() {
    let doc = read(
        r#"{"format":"other/1","blocks":7,"format":"isonomic.doc/1","blocks":[
            {"id":"1","id":"2","type":"code","type":"paragraph",
             "content":{"text":"a"},"content":{"text":"b"},"props":{"k":1,"k":2}}]}"#,
    )
    .unwrap();
    assert_eq!(ids(&doc), [2]);
    let block = doc.get(BlockId(2)).unwrap();
    assert_eq!(block.content, Content::Inline(InlineText::plain("b")));
    assert_eq!(block.props.get("k"), Some(&PropValue::Int(2)));
    sound(&doc);
}

#[test]
fn each_limit_leaves_out_the_block_that_passes_it_and_what_is_under_it() {
    let limits =
        Limits { blocks: 6, depth: 2, text_bytes: 4, runs: 2, props: 1, ..Limits::default() };
    let doc = read_with(
        &wrap(
            r#"{"id":"1","type":"paragraph","content":{"text":"four"},"children":[
                  {"id":"2","type":"paragraph","children":[
                      {"id":"3","type":"paragraph","children":[{"id":"4","type":"paragraph"}]}]}]},
               {"id":"5","type":"paragraph","content":{"text":"fives"},"children":[
                  {"id":"6","type":"paragraph"}]},
               {"id":"7","type":"paragraph","content":{"text":"abc","marks":[
                  {"start":1,"end":2,"type":"bold"}]},"children":[{"id":"8","type":"paragraph"}]},
               {"id":"9","type":"paragraph","content":{"text":"abc","marks":[
                  {"start":0,"end":2,"type":"bold"}]}},
               {"id":"a","type":"paragraph","props":{"x":1,"y":2},"children":[
                  {"id":"b","type":"paragraph"}]},
               {"id":"c","type":"paragraph","props":{"x":1},"tunes":{"x":1,"y":2}},
               {"id":"d","type":"paragraph","props":{"x":1},"tunes":{"y":2}},
               {"id":"e","type":"code","content":{"text":"￼￼four"}},
               {"id":"f","type":"paragraph"},
               {"id":"10","type":"paragraph"},
               {"id":"11","type":"paragraph"}"#,
        ),
        limits,
    )
    .unwrap();
    // 3 is too deep, 5 too long, 7 has three runs, a and c too many
    // props, d's props and tunes together hold more bytes than its
    // text may, and e is over the text limit as written.
    assert_eq!(ids(&doc), [1, 2, 9, 0xf, 0x10, 0x11]);
    sound(&doc);
}

#[test]
fn the_block_limit_counts_blocks_at_every_level() {
    let blocks: Vec<String> = (1..=40)
        .map(|n| {
            format!(
                r#"{{"id":"{n:x}","type":"paragraph","children":[{{"id":"1{n:03x}","type":"paragraph"}}]}}"#
            )
        })
        .collect();
    let limits = Limits { blocks: 25, ..Limits::default() };
    let doc = read_with(&wrap(&blocks.join(",")), limits).unwrap();
    assert_eq!(doc.len(), 25);
    // Document order: each parent is followed by its child.
    assert_eq!(doc.root().len(), 13);
    assert_eq!(doc.children(Some(BlockId(12))).len(), 1);
    assert!(doc.children(Some(BlockId(13))).is_empty());
    sound(&doc);
    let none = Limits { blocks: 0, ..Limits::default() };
    assert!(read_with(&wrap(&blocks.join(",")), none).unwrap().is_empty());
}

fn nested(levels: usize) -> String {
    let mut text = String::new();
    for level in 1..=levels {
        text.push_str(&format!(r#"{{"id":"{level:x}","type":"paragraph","children":["#));
    }
    for _ in 0..levels {
        text.push_str("]}");
    }
    wrap(&text)
}

#[test]
fn nesting_is_cut_at_the_depth_limit() {
    let doc = read(&nested(32)).unwrap();
    assert_eq!(doc.len(), 32);
    assert_eq!(doc.depth(BlockId(32)), 32);
    sound(&doc);
    let doc = read(&nested(33)).unwrap();
    assert_eq!(doc.len(), 32);
    assert!(!doc.contains(BlockId(33)));
    sound(&doc);
    let doc = read(&nested(60)).unwrap();
    assert_eq!(doc.len(), 32);
    let shallow = Limits { depth: 1, ..Limits::default() };
    assert_eq!(ids(&read_with(&nested(5), shallow).unwrap()), [1]);
    let flat = Limits { depth: 0, ..Limits::default() };
    assert!(read_with(&nested(5), flat).unwrap().is_empty());
}

#[test]
fn nesting_far_past_any_limit_is_refused_without_a_crash() {
    for input in [nested(200), nested(20_000)] {
        assert!(matches!(read(&input), Err(FormatError::Syntax(_))));
    }
    let brackets = format!("{}{}", "[".repeat(100_000), "]".repeat(100_000));
    assert!(matches!(read(&brackets), Err(FormatError::Syntax(_))));
    let props = format!(
        r#"{{"id":"1","type":"paragraph","props":{{"deep":{}{}}}}}"#,
        "[".repeat(100_000),
        "]".repeat(100_000)
    );
    assert!(matches!(read(&wrap(&props)), Err(FormatError::Syntax(_))));
}

#[test]
fn a_wide_document_reads_in_order_and_writes_back_the_same() {
    let blocks: Vec<String> = (1..=5_000)
        .map(|n| format!(r#"{{"id":"{n:x}","type":"paragraph","content":{{"text":"line {n}"}}}}"#))
        .collect();
    let doc = read(&wrap(&blocks.join(","))).unwrap();
    assert_eq!(doc.len(), 5_000);
    assert_eq!(ids(&doc), (1..=5_000).collect::<Vec<u128>>());
    assert_eq!(doc.get(BlockId(5_000)).unwrap().content.text(), "line 5000");
    sound(&doc);
}

#[test]
fn text_at_the_limit_is_kept_and_one_byte_more_is_not() {
    let limits = Limits { text_bytes: 4096, ..Limits::default() };
    let at = "é".repeat(2048);
    let over = format!("{at}a");
    let doc = read_with(
        &wrap(&format!(
            r#"{{"id":"1","type":"paragraph","content":{{"text":"{at}"}}}},
               {{"id":"2","type":"paragraph","content":{{"text":"{over}"}}}}"#
        )),
        limits,
    )
    .unwrap();
    assert_eq!(ids(&doc), [1]);
    assert_eq!(doc.get(BlockId(1)).unwrap().content.len(), 4096);
    sound(&doc);
}

#[test]
fn reading_is_deterministic_and_leaves_nothing_behind() {
    let input = wrap(
        r#"{"id":"2","type":"paragraph","props":{"b":1,"a":2},"content":{"marks":[
              {"type":"bold","end":2,"start":0}],"text":"abc"}},
           {"id":"2","type":"paragraph"},{"id":"1","type":"paragraph"}"#,
    );
    let first = read(&input).unwrap();
    let second = read(&input).unwrap();
    assert_eq!(to_json_string(&first), to_json_string(&second));
    assert_eq!(ids(&first), [2, 1]);
    // A refused read in between changes nothing about the next one.
    assert!(read("{").is_err());
    assert_eq!(to_json_string(&read(&input).unwrap()), to_json_string(&first));
}

#[test]
#[ignore = "issue #45"]
fn a_deeply_nested_property_reads_back() {
    let mut doc = Document::new(registry());
    let mut value = PropValue::Null;
    for _ in 0..200 {
        value = PropValue::List(vec![value]);
    }
    let block = BlockDraft::new(BlockId(1), "paragraph").prop("deep", value);
    doc.apply(&Op::InsertBlock { parent: None, index: 0, block }).unwrap();
    let back = from_json(&to_json_string(&doc), registry(), Limits::default()).unwrap();
    assert_eq!(back.get(BlockId(1)), doc.get(BlockId(1)));
}

#[test]
fn a_document_under_a_raised_depth_limit_reads_back() {
    let limits = Limits { depth: 100, ..Limits::default() };
    let mut doc = Document::with_limits(registry(), limits.clone());
    let mut parent = None;
    for n in 1..=100u128 {
        let block = BlockDraft::new(BlockId(n), "paragraph");
        doc.apply(&Op::InsertBlock { parent, index: 0, block }).unwrap();
        parent = Some(BlockId(n));
    }
    let back = from_json(&to_json_string(&doc), registry(), limits).unwrap();
    assert_eq!(back.len(), 100);
}

#[test]
fn a_document_at_the_deepest_depth_the_reader_takes_reads_back() {
    // 128 levels of blocks, the most the reader makes room for, each
    // with a property nested 120 deep.
    let limits = Limits { depth: 128, ..Limits::default() };
    let mut doc = Document::with_limits(registry(), limits.clone());
    let mut parent = None;
    for n in 1..=128u128 {
        let block = BlockDraft::new(BlockId(n), "paragraph").prop("deep", vec_of(120));
        doc.apply(&Op::InsertBlock { parent, index: 0, block }).unwrap();
        parent = Some(BlockId(n));
    }
    let text = to_json(&doc).to_string();
    // Read on half the stack a test thread gets, to leave room.
    let read = std::thread::Builder::new().stack_size(1 << 20);
    let (input, reading) = (text.clone(), limits.clone());
    let back = read.spawn(move || from_json(&input, registry(), reading)).unwrap().join();
    let back = back.unwrap().unwrap();
    assert_eq!(back.len(), 128);
    assert_eq!(back.get(BlockId(128)), doc.get(BlockId(128)));
    // A deeper depth limit makes no more room.
    let limits = Limits { depth: 10_000, ..limits };
    let deeper = format!(r#"{{"format":"isonomic.doc/1","blocks":[{}]}}"#, "[".repeat(400));
    assert!(matches!(from_json(&deeper, registry(), limits), Err(FormatError::Syntax(_))));
}

/// A value of lists nested `levels` deep.
fn vec_of(levels: usize) -> PropValue {
    (0..levels).fold(PropValue::Null, |value, _| PropValue::List(vec![value]))
}

#[test]
fn nesting_deeper_than_any_document_is_refused_without_overflowing() {
    let limits = Limits { depth: usize::MAX, ..Limits::default() };
    for open in ["[", "{\"a\":"] {
        let input = format!(r#"{{"format":"isonomic.doc/1","blocks":[{}]}}"#, open.repeat(1 << 20));
        let error = from_json(&input, registry(), limits.clone()).unwrap_err();
        assert!(matches!(error, FormatError::Syntax(_)), "{error:?}");
    }
    // Brackets inside strings do not count.
    let text = "[".repeat(1000);
    let input = format!(
        r#"{{"format":"isonomic.doc/1","blocks":[{{"id":"1","type":"p","content":{{"text":"{text}"}}}}]}}"#
    );
    assert_eq!(from_json(&input, registry(), Limits::default()).unwrap().len(), 1);
}

#[test]
fn text_after_the_document_is_refused() {
    let input = r#"{"format":"isonomic.doc/1","blocks":[]} x"#;
    assert!(matches!(from_json(input, registry(), Limits::default()), Err(FormatError::Syntax(_))));
    let input = "{\"format\":\"isonomic.doc/1\",\"blocks\":[]}\n\t ";
    assert!(from_json(input, registry(), Limits::default()).is_ok());
}
