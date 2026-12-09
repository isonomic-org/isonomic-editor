// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The canonical JSON reader on hostile text: bad mark ranges and
//! misplaced atoms are dropped, and the text itself is kept.

mod common;

use common::{ids, inline, read, registry, sound, wrap};
use editor_formats::{FormatError, to_json, to_json_head};
use editor_model::{
    ATOM_CHAR, Atom, BlockDraft, BlockId, Content, Document, InlineText, Mark, MarkKind, Marks, Op,
    PropValue, Props,
};

#[test]
fn bad_mark_ranges_are_dropped_and_good_ones_kept() {
    // "aé👍🏽e\u{301}z": a 0, é 1..3, thumb 3..7, tone 7..11, e 11, accent 12..14, z 14.
    let doc = read(&wrap(
        r#"{"id":"1","type":"paragraph","content":{"text":"aé👍🏽e\u0301 z","marks":[
            {"start":2,"end":3,"type":"bold"},
            {"start":0,"end":2,"type":"bold"},
            {"start":4,"end":6,"type":"bold"},
            {"start":3,"end":1,"type":"bold"},
            {"start":0,"end":17,"type":"bold"},
            {"start":17,"end":17,"type":"bold"},
            {"start":18446744073709551615,"end":18446744073709551615,"type":"bold"},
            {"start":0,"end":18446744073709551616,"type":"bold"},
            {"start":-1,"end":1,"type":"bold"},
            {"start":0.0,"end":1.0,"type":"bold"},
            {"start":"0","end":"1","type":"bold"},
            {"start":null,"end":1,"type":"bold"},
            {"end":1,"type":"bold"},
            {"start":0,"type":"bold"},
            {"start":0,"end":1},
            {"start":0,"end":1,"type":"Bold"},
            {"start":0,"end":1,"type":""},
            {"start":0,"end":1,"type":7},
            {"start":0,"end":1,"type":"link"},
            {"start":0,"end":1,"type":"link","value":7},
            {"start":0,"end":1,"type":"link","value":null},
            {"start":0,"end":1,"type":"color","value":["red"]},
            {"start":0,"end":1,"type":"highlight","value":{}},
            7, null, "bold", [0,1,"bold"], {},
            {"start":0,"end":0,"type":"italic"},
            {"start":16,"end":16,"type":"italic"},
            {"start":15,"end":16,"type":"strike","value":"ignored"}
        ]}}"#,
    ))
    .unwrap();
    let text = inline(&doc, 1);
    assert_eq!(text.text(), "aé👍🏽e\u{301} z");
    let strike = InlineText::styled("z", Marks::default().with(Mark::Strike));
    let mut expected = InlineText::plain("aé👍🏽e\u{301} ");
    expected.append(&strike);
    assert_eq!(text, expected);
    sound(&doc);
}

#[test]
fn marks_that_are_not_a_list_and_content_that_is_not_an_object_read_as_plain_or_empty() {
    for marks in ["null", "7", "\"bold\"", "{\"start\":0,\"end\":1,\"type\":\"bold\"}"] {
        let doc = read(&wrap(&format!(
            r#"{{"id":"1","type":"paragraph","content":{{"text":"ab","marks":{marks},"atoms":{marks}}}}}"#
        )))
        .unwrap();
        assert_eq!(inline(&doc, 1), InlineText::plain("ab"), "{marks}");
    }
    for content in ["null", "7", "\"text\"", "[\"text\"]", "{}", "{\"text\":7}", "{\"text\":null}"]
    {
        let doc = read(&wrap(&format!(r#"{{"id":"1","type":"paragraph","content":{content}}}"#)))
            .unwrap();
        assert_eq!(doc.get(BlockId(1)).unwrap().content, Content::Inline(InlineText::new()));
        sound(&doc);
    }
    // Marks on empty text, and children that are not a list.
    let doc = read(&wrap(
        r#"{"id":"1","type":"paragraph","children":{"id":"2","type":"paragraph"},
            "content":{"text":"","marks":[{"start":0,"end":0,"type":"bold"},{"start":0,"end":1,"type":"bold"}]}}"#,
    ))
    .unwrap();
    assert_eq!(ids(&doc), [1]);
    assert!(inline(&doc, 1).runs().is_empty());
    sound(&doc);
}

#[test]
fn overlapping_marks_merge_and_a_later_value_wins_where_they_overlap() {
    let doc = read(&wrap(
        r#"{"id":"1","type":"paragraph","content":{"text":"abcdef","marks":[
            {"start":0,"end":3,"type":"bold"},{"start":2,"end":5,"type":"bold"},
            {"start":3,"end":3,"type":"italic"},
            {"start":0,"end":4,"type":"link","value":"https://a.example"},
            {"start":2,"end":6,"type":"link","value":"https://b.example"},
            {"start":5,"end":6,"type":"link","value":""}]}}"#,
    ))
    .unwrap();
    let text = inline(&doc, 1);
    assert!(text.range_has(0..5, MarkKind::Bold) && !text.range_has(5..6, MarkKind::Bold));
    assert!(!text.range_has(0..6, MarkKind::Italic));
    assert_eq!(text.marks_at(1).link.as_deref(), Some("https://a.example"));
    assert_eq!(text.marks_at(3).link.as_deref(), Some("https://b.example"));
    let json = to_json(&doc);
    let marks = json["blocks"][0]["content"]["marks"].as_array().unwrap();
    assert_eq!(marks.len(), 4, "one bold range and three link ranges: {marks:?}");
    sound(&doc);
}

#[test]
fn atoms_are_read_only_where_a_placeholder_stands() {
    let doc = read(&wrap(
        r#"{"id":"1","type":"paragraph","content":{"text":"a￼é￼￼","atoms":[
            {"at":1,"kind":"mention","attrs":{"label":"Ada"}},
            {"at":1,"kind":"date","attrs":"today"},
            {"at":0,"kind":"mention"},
            {"at":2,"kind":"mention"},
            {"at":4,"kind":"mention"},
            {"at":5,"kind":"mention"},
            {"at":6,"kind":""},
            {"at":6,"kind":7},
            {"at":6},
            {"at":"9","kind":"mention"},
            {"at":-1,"kind":"mention"},
            {"at":9.0,"kind":"mention"},
            {"at":18446744073709551615,"kind":"mention"},
            {"at":18446744073709551614,"kind":"mention"},
            {"at":12,"kind":"mention"},
            {"kind":"mention"},
            7, null, [], {},
            {"at":9,"kind":"date","attrs":{"iso":"2026-12-06"}}],
          "marks":[{"start":0,"end":12,"type":"bold"}]}}"#,
    ))
    .unwrap();
    let text = inline(&doc, 1);
    assert_eq!(text.text(), format!("a{ATOM_CHAR}é{ATOM_CHAR}{ATOM_CHAR}"));
    let atoms: Vec<(usize, &Atom)> =
        text.spans().filter_map(|(span, run)| Some((span.start, run.atom.as_ref()?))).collect();
    // The second entry for offset 1 replaced the first; its attrs were not a map.
    assert_eq!(atoms.len(), 2);
    assert_eq!(atoms[0], (1, &Atom { kind: "date".into(), attrs: Props::new() }));
    assert_eq!(atoms[1].0, 9);
    assert_eq!(atoms[1].1.attrs.get("iso"), Some(&PropValue::Text("2026-12-06".into())));
    assert!(text.range_has(0..12, MarkKind::Bold));
    sound(&doc);
}

#[test]
fn text_kept_plain_or_not_at_all_sheds_marks_and_atoms() {
    let content = r#"{"text":"x￼y","atoms":[{"at":1,"kind":"mention"}],
                      "marks":[{"start":0,"end":5,"type":"bold"}]}"#;
    let doc = read(&wrap(&format!(
        r#"{{"id":"1","type":"code","content":{content}}},
           {{"id":"2","type":"divider","content":{content}}},
           {{"id":"3","type":"acme.poll","content":{content}}}"#
    )))
    .unwrap();
    assert_eq!(doc.get(BlockId(1)).unwrap().content, Content::Plain("xy".into()));
    assert_eq!(doc.get(BlockId(2)).unwrap().content, Content::None);
    // A type the registry does not know keeps everything.
    let unknown = inline(&doc, 3);
    assert_eq!(unknown.runs().len(), 3);
    assert!(unknown.range_has(0..5, MarkKind::Bold));
    sound(&doc);
    let json = to_json(&doc);
    assert!(json["blocks"][1]["content"].is_null());
    assert_eq!(json["blocks"][0]["content"], serde_json::json!({ "text": "xy" }));
}

#[test]
fn escapes_and_odd_characters_in_text_survive() {
    let doc = read(&wrap(
        r#"{"id":"1","type":"a\u0000b\n`","content":{"text":"\u0000👍‍\n\t\"\\ "},
            "props":{"\u0000":"\u0000"}}"#,
    ))
    .unwrap();
    let block = doc.get(BlockId(1)).unwrap();
    assert_eq!(block.kind.as_str(), "a\0b\n`");
    assert_eq!(block.content.text(), "\0👍\u{200d}\n\t\"\\\u{2028}");
    sound(&doc);
    // A lone surrogate is not text.
    let lone = wrap(r#"{"id":"1","type":"paragraph","content":{"text":"\ud83d"}}"#);
    assert!(matches!(read(&lone), Err(FormatError::Syntax(_))));
}

#[test]
fn a_written_document_reads_back_whatever_its_props_marks_and_atoms() {
    let mut doc = Document::new(registry());
    let mut text = InlineText::styled("ab", Marks::default().with(Mark::Link(String::new())));
    let atom = Atom { kind: "mention".into(), attrs: Props::from([("n".into(), 1.into())]) };
    text.append(&InlineText::atom(atom.clone(), Marks::default().with(Mark::Bold)));
    text.append(&InlineText::atom(atom, Marks::default().with(Mark::Bold)));
    text.append(&InlineText::styled("c", Marks::default().with(Mark::Color("red".into()))));
    text.append(&InlineText::styled("d", Marks::default().with(Mark::Color("blue".into()))));
    let mut draft = BlockDraft::new(BlockId(1), "paragraph").text(text);
    draft.props.insert("float".into(), PropValue::Float(0.1));
    draft.props.insert("whole".into(), PropValue::Float(2.0));
    draft.props.insert("neg".into(), PropValue::Float(-0.0));
    draft.props.insert("int".into(), PropValue::Int(i64::MAX));
    draft.props.insert("list".into(), PropValue::List(vec![PropValue::Null, false.into()]));
    draft.tunes.insert("map".into(), PropValue::Map(Props::from([("k".into(), "v".into())])));
    doc.apply(&Op::InsertBlock { parent: None, index: 0, block: draft }).unwrap();
    let child = BlockDraft::new(BlockId(2), "divider");
    doc.apply(&Op::InsertBlock { parent: Some(BlockId(1)), index: 0, block: child }).unwrap();
    sound(&doc);
    // The head of a document is a document.
    let head = to_json_head(&doc, 0).to_string();
    assert!(read(&head).unwrap().is_empty());
    assert_eq!(to_json_head(&doc, 1), to_json(&doc));
}
