// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading: `$table` lifted into the table and out of the properties,
//! a `table` with no `$table` an empty table, `$table` kept on every
//! other type and by a reader that knows no tables.

use editor_formats::to_json_string;
use editor_model::*;

use crate::support::*;

#[test]
fn reading_lifts_the_table_out_of_the_properties() {
    let text = to_json_string(&example());
    let doc = read(&text);
    let block = doc.get(TABLE).unwrap();
    assert!(!block.props.contains_key(TABLE_KEY), "the model's properties never hold it");
    assert_eq!(block.props.get("header_row"), Some(&PropValue::Bool(true)));
    let table = table(&doc, TABLE);
    assert_eq!(table.rows(), [HEAD, BODY]);
    let columns: Vec<ColumnId> = table.columns().iter().map(|column| column.id).collect();
    assert_eq!(columns, [NAME, TOTAL]);
    assert_eq!(table.columns()[1].width, Some(12.5));
    assert_eq!(table.columns()[1].align, Some(Align::Right));
    assert_eq!(cell_text(table, HEAD, TOTAL), "Total");
    assert_eq!(table.filled(), 2);
    assert_eq!(doc.filled_cells(), 2);
    assert_eq!(doc.over_limit(TABLE), None);
    assert_eq!(doc.get(TABLE), example().get(TABLE));
}

#[test]
fn a_table_with_no_table_property_is_an_empty_table_and_its_content_is_ignored() {
    for content in ["null", r#"{"text":"stray"}"#, "7", r#""text""#] {
        let text = wrap(&format!(
            r#"{{"id":"{TABLE}","type":"table","props":{{"header_row":false}},"tunes":{{}},"content":{content},"children":[]}}"#
        ));
        let doc = read(&text);
        let table = table(&doc, TABLE);
        assert!(table.rows().is_empty() && table.columns().is_empty(), "{content}");
        assert!(!doc.get(TABLE).unwrap().content.has_text());
        assert_eq!(doc.get(TABLE).unwrap().props.get("header_row"), Some(&PropValue::Bool(false)));
        sound(&doc);
    }
}

#[test]
fn table_is_an_unknown_property_on_any_other_type_and_is_kept() {
    let raw = r#"{"rows":[{"id":"000000000000000a000000000000000a","cells":{}}],"columns":[]}"#;
    let text = wrap(&format!(
        r#"{{"id":"{TABLE}","type":"paragraph","props":{{"$table":{raw}}},"tunes":{{}},"content":{{"text":"hi"}},"children":[]}}"#
    ));
    let doc = read(&text);
    let block = doc.get(TABLE).unwrap();
    assert_eq!(block.content.text(), "hi");
    assert!(block.content.table().is_none());
    assert!(matches!(block.props.get(TABLE_KEY), Some(PropValue::Map(_))));
    let back = to_json_string(&doc);
    assert_eq!(read(&back).get(TABLE), doc.get(TABLE));
    assert!(back.contains("\"$table\""), "{back}");
    sound(&doc);
}

#[test]
fn a_reader_that_knows_no_tables_writes_a_table_back_byte_for_byte() {
    let mut doc = example();
    let key = CellKey::new(BODY, NAME);
    let mut with = InlineText::plain("Pears");
    with.add_mark(0..5, &Mark::new(MarkKind::Link, Some("https://example.com"))).unwrap();
    doc.apply(&Op::ReplaceCellText { table: TABLE, cell: key, range: 0..0, with }).unwrap();
    let text = to_json_string(&doc);
    let kept = read_in(&text, plain(), Limits::default());
    let block = kept.get(TABLE).unwrap();
    assert!(block.props.contains_key(TABLE_KEY), "kept as stored");
    assert!(!kept.edits_text(TABLE), "an unknown block");
    assert_eq!(to_json_string(&kept), text);
    // And a reader that knows tables makes the table of it again.
    assert_eq!(read(&to_json_string(&kept)).get(TABLE), doc.get(TABLE));
}

#[test]
fn a_table_inside_a_list_item_and_after_text_reads_in_place() {
    let raw = format!(
        r#"{{"columns":[{{"id":"{}"}}],"rows":[{{"id":"{}","cells":{{"{}":{{"text":"x"}}}}}}]}}"#,
        hex(NAME.0),
        hex(HEAD.0),
        hex(NAME.0)
    );
    let table_block = format!(
        r#"{{"id":"{TABLE}","type":"table","props":{{"$table":{raw}}},"tunes":{{}},"content":null,"children":[]}}"#
    );
    let text = wrap(&format!(
        r#"{{"id":"{}","type":"paragraph","props":{{}},"tunes":{{}},"content":{{"text":"a"}},"children":[{table_block}]}}"#,
        BlockId(1)
    ));
    let doc = read(&text);
    assert_eq!(doc.parent(TABLE), Some(BlockId(1)));
    assert_eq!(cell_text(table(&doc, TABLE), HEAD, NAME), "x");
    sound(&doc);
}

#[test]
fn the_typed_payload_of_a_copied_table_carries_it() {
    let doc = example();
    let block = doc.get(TABLE).unwrap();
    let one = serde_json::json!({
        "format": editor_formats::FORMAT,
        "blocks": [editor_formats::block_to_json(&doc, block)],
    });
    let back = read(&one.to_string());
    assert_eq!(back.get(TABLE), doc.get(TABLE));
}

#[test]
fn a_tagged_fence_that_holds_a_table_reads_as_one() {
    let doc = example();
    let body = serde_json::to_string(&block_json(&doc, TABLE)).unwrap();
    let markdown = format!("before\n\n```isonomic:table\n{body}\n```\n\nafter\n");
    let read = editor_formats::from_markdown(&markdown, tables(), &mut SeqIds::new(1));
    let block = read.get(TABLE).expect("the table keeps its ID");
    assert!(!block.props.contains_key(TABLE_KEY));
    assert_eq!(block.content, doc.get(TABLE).unwrap().content);
}

#[test]
fn a_known_type_with_table_and_no_text_keeps_its_empty_text() {
    let text = wrap(&format!(
        r#"{{"id":"{TABLE}","type":"paragraph","props":{{"$table":{{"rows":[]}}}},"tunes":{{}},"content":{{"text":""}},"children":[]}}"#
    ));
    for registry in [tables(), plain()] {
        let doc = read_in(&text, registry, Limits::default());
        let value = block_json(&doc, TABLE);
        assert_eq!(value["content"], serde_json::json!({ "text": "" }));
        assert!(value["props"].get(TABLE_KEY).is_some());
        sound(&doc);
    }
}
