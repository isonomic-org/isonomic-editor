// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The document tools, called as a harness calls them.

use editor_blocks::{normalizer, standard_registry};
use editor_formats::to_markdown;
use editor_service::*;
use editor_store::{AgentSession, Store};
use serde_json::{Value, json};

/// A page and an agent's session on it, kept in step by the updates.
struct Desk {
    page: Store,
    session: AgentSession,
}

impl Desk {
    fn new(markdown: &str) -> Self {
        let mut page = Store::new(standard_registry().into(), 1);
        page.set_normalizer(normalizer());
        let mut session = AgentSession::start("Helper", &page, 2).unwrap();
        session.store_mut().set_normalizer(normalizer());
        let mut desk = Self { page, session };
        if !markdown.is_empty() {
            desk.edit(json!([{ "op": "insert", "at": "start", "markdown": markdown }]));
        }
        desk
    }

    fn call(&mut self, tool: &str, args: Value) -> Result<Value, Refusal> {
        let before = to_markdown(&self.session.read());
        let response = serve_json(&mut self.session, tool, &args.to_string());
        if response.answer.is_err() {
            assert!(response.update.is_empty());
            assert_eq!(to_markdown(&self.session.read()), before, "a refusal changes nothing");
        }
        if !response.update.is_empty() {
            self.page.import(&response.update).unwrap();
        }
        assert_eq!(self.page.version(), self.session.store().version());
        response.answer
    }

    fn edit(&mut self, operations: Value) -> Value {
        self.call("doc.edit", json!({ "operations": operations })).unwrap()
    }

    fn refused(&mut self, operations: Value) -> Refusal {
        self.call("doc.edit", json!({ "operations": operations })).unwrap_err()
    }

    fn read(&mut self, args: Value) -> Value {
        self.call("doc.read", args).unwrap()
    }

    /// The block whose Markdown is `markdown`.
    fn id(&mut self, markdown: &str) -> String {
        let read = self.read(json!({ "limit": 1000 }));
        let blocks = read["blocks"].as_array().unwrap();
        let found = blocks.iter().find(|b| b["markdown"] == markdown);
        found.unwrap_or_else(|| panic!("no {markdown:?} in {read}"))["id"].as_str().unwrap().into()
    }

    fn markdown(&self) -> String {
        to_markdown(&self.page.snapshot())
    }
}

#[test]
fn the_schemas_are_json_and_their_examples_are_calls() {
    for tool in TOOLS {
        let schema: Value = serde_json::from_str(tool.schema).unwrap();
        assert_eq!(schema["type"], "object");
        assert!(schema["description"].is_string());
        for example in schema["examples"].as_array().unwrap() {
            Request::parse(tool.name, &example.to_string()).unwrap();
        }
    }
    // Every operation the schema names has an example.
    let edit: Value = serde_json::from_str(TOOLS[1].schema).unwrap();
    let named = edit["properties"]["operations"]["items"]["oneOf"].as_array().unwrap();
    let examples = edit["examples"].to_string();
    for operation in named {
        let name = &operation["properties"]["op"]["const"];
        assert!(examples.contains(&format!("\"op\":{name}")), "{name}");
    }
}

#[test]
fn reads_come_with_ids_and_in_pages() {
    let mut desk = Desk::new("# Title\n\n- one\n  - two\n\n**bold** end\n");
    let read = desk.read(json!({}));
    let blocks = read["blocks"].as_array().unwrap();
    let said: Vec<&str> = blocks.iter().map(|b| b["markdown"].as_str().unwrap()).collect();
    assert_eq!(said, ["# Title", "- one", "- two", "**bold** end"]);
    assert_eq!(blocks[2]["parent"], blocks[1]["id"]);
    assert_eq!((&blocks[1]["depth"], &blocks[2]["depth"]), (&json!(0), &json!(1)));
    assert!(read.get("next").is_none());

    let first = desk.read(json!({ "limit": 3 }));
    assert_eq!(first["next"], blocks[3]["id"]);
    let rest = desk.read(json!({ "from": first["next"] }));
    assert_eq!(rest["blocks"].as_array().unwrap(), &blocks[3..]);
    let some = desk.read(json!({ "from": blocks[1]["id"], "to": blocks[2]["id"] }));
    assert_eq!(some["blocks"].as_array().unwrap(), &blocks[1..3]);
    let under = desk.read(json!({ "under": blocks[1]["id"] }));
    assert_eq!(under["blocks"].as_array().unwrap(), &blocks[1..3]);

    let full = desk.read(json!({ "format": "json", "from": blocks[3]["id"] }));
    let bold = &full["blocks"][0];
    assert_eq!(
        (&bold["type"], &bold["content"]["text"]),
        (&json!("paragraph"), &json!("bold end"))
    );
    assert_eq!(bold["content"]["marks"][0]["type"], "bold");
}

#[test]
fn a_page_holds_only_so_much() {
    let mut desk = Desk::new("");
    let long = "word ".repeat(12_000);
    for _ in 0..10 {
        desk.edit(json!([{ "op": "insert", "at": "end", "block": { "type": "paragraph", "text": long } }]));
    }
    let (mut from, mut pages, mut seen) = (Value::Null, 0, 0);
    loop {
        let read = desk.read(json!({ "from": from }));
        assert!(read.to_string().len() < MOST_PAGE_BYTES + 100);
        seen += read["blocks"].as_array().unwrap().len();
        pages += 1;
        match read.get("next") {
            Some(next) => from = next.clone(),
            None => break,
        }
    }
    assert!(pages >= 3 && seen >= 10, "{pages} pages, {seen} blocks");

    let mut desk = Desk::new("");
    let quotes = "\"\u{1}é".repeat(100_000);
    desk.edit(
        json!([{ "op": "insert", "at": "start", "block": { "type": "code", "text": quotes } }]),
    );
    for format in ["markdown", "json"] {
        let read = desk.read(json!({ "format": format }));
        assert!(read.to_string().len() < MOST_PAGE_BYTES + 1_000);
        assert_eq!(read["blocks"][0]["cut"]["text_bytes"], quotes.len());
        assert!(quotes.starts_with(read["blocks"][0]["text"].as_str().unwrap()));
    }
}

#[test]
fn an_edit_does_all_its_operations_as_one_step() {
    let mut desk = Desk::new("# Title\n\nfirst teh words\n\nlast\n");
    let (title, first, last) = (desk.id("# Title"), desk.id("first teh words"), desk.id("last"));
    let done = desk.edit(json!([
        { "op": "replace_text", "id": first, "find": "teh", "markdown": "**the**" },
        { "op": "insert", "after": title, "markdown": "- a\n  - b\n- c" },
        { "op": "insert", "at": "end", "block": { "type": "todo", "props": { "checked": true }, "text": "*as is*" } },
        { "op": "set_props", "id": title, "props": { "level": 2 } },
        { "op": "set_type", "id": last, "type": "quote" },
        { "op": "move", "id": last, "after": title },
        { "op": "replace_text", "id": first, "range": [0, 5], "text": "1st" },
    ]));
    let want = "## Title\n\n> last\n\n- a\n  - b\n- c\n\n1st **the** words\n\n- [x] \\*as is\\*\n";
    assert_eq!(desk.markdown(), want);
    assert_eq!(done["inserted"].as_array().unwrap().len(), 3, "the outermost: a, c and the to-do");

    // One step of the agent's, which the person's undo does not touch.
    assert!(!desk.page.can_undo());
    assert!(desk.session.undo().is_some());
    assert_eq!(to_markdown(&desk.session.read()), "# Title\n\nfirst teh words\n\nlast\n");
}

#[test]
fn places_count_a_moved_block_out() {
    let mut desk = Desk::new("a\n\nb\n\nc\n\nd\n");
    let (a, c) = (desk.id("a"), desk.id("c"));
    desk.edit(json!([{ "op": "move", "id": a, "after": c }]));
    assert_eq!(desk.markdown(), "b\n\nc\n\na\n\nd\n");
    desk.edit(json!([{ "op": "move", "id": c, "at": "end" }]));
    assert_eq!(desk.markdown(), "b\n\na\n\nd\n\nc\n");
    desk.edit(json!([{ "op": "move", "id": c, "at": "end" }]));
    desk.edit(json!([{ "op": "move", "id": c, "at": "start" }]));
    assert_eq!(desk.markdown(), "c\n\nb\n\na\n\nd\n");
    desk.edit(json!([{ "op": "set_type", "id": c, "type": "bulleted_list" }, { "op": "move", "id": a, "into": c }]));
    desk.edit(json!([{ "op": "delete", "id": c }]));
    assert_eq!(desk.markdown(), "b\n\nd\n");
}

#[test]
fn refusals_say_what_is_wrong_and_change_nothing() {
    let mut desk = Desk::new("one one\n\n---\n\nend\n");
    let (one, rule) = (desk.id("one one"), desk.id("---"));
    let gone = "00000000000000090000000000000001";
    let good = json!({ "op": "replace_text", "id": one, "text": "changed" });
    let cases = [
        (
            json!([good, { "op": "delete", "id": gone }]),
            Code::UnknownBlock,
            "operation 1: unknown block",
        ),
        (
            json!([{ "op": "replace_text", "id": one, "find": "one", "text": "" }]),
            Code::Refused,
            "more than once",
        ),
        (
            json!([{ "op": "replace_text", "id": one, "find": "two", "text": "" }]),
            Code::Refused,
            "not in the block",
        ),
        (
            json!([{ "op": "replace_text", "id": one, "range": [3, 99], "text": "" }]),
            Code::Refused,
            "range",
        ),
        (
            json!([{ "op": "replace_text", "id": one, "range": [3, 1], "text": "" }]),
            Code::BadRequest,
            "ends before",
        ),
        (json!([{ "op": "replace_text", "id": rule, "text": "x" }]), Code::Refused, "no text"),
        (
            json!([{ "op": "replace_text", "id": one, "markdown": "a\n\nb" }]),
            Code::BadRequest,
            "more than one",
        ),
        (json!([{ "op": "insert", "markdown": "x" }]), Code::BadRequest, "`after`"),
        (json!([{ "op": "insert", "at": "end" }]), Code::BadRequest, "`markdown`"),
        (
            json!([{ "op": "insert", "at": "end", "block": { "type": "nonsense" } }]),
            Code::Refused,
            "nonsense",
        ),
        (
            json!([{ "op": "insert", "into": rule, "markdown": "x" }]),
            Code::Refused,
            "does not go inside",
        ),
        (json!([{ "op": "move", "id": one, "into": one }]), Code::Refused, "subtree"),
        (
            json!([{ "op": "set_props", "id": gone, "props": {} }]),
            Code::UnknownBlock,
            "unknown block",
        ),
        (json!([{ "op": "paint", "id": one }]), Code::BadRequest, "paint"),
        (json!([{ "op": "delete", "id": one, "why": 1 }]), Code::BadRequest, "why"),
        (json!([]), Code::BadRequest, "1 to 1000"),
        (json!(vec![good.clone(); 1001]), Code::BadRequest, "1 to 1000"),
    ];
    for (operations, code, says) in cases {
        let why = desk.refused(operations.clone());
        assert_eq!(why.code, code, "{operations}: {why}");
        assert!(why.message.contains(says), "{operations}: {why}");
    }
    assert_eq!(desk.call("doc.burn", json!({})).unwrap_err().code, Code::BadRequest);
    assert_eq!(
        desk.call("doc.read", json!({ "from": gone })).unwrap_err().code,
        Code::UnknownBlock
    );
    let shown = serve_json(&mut desk.session, "doc.read", "[").to_json();
    assert_eq!(shown["error"]["code"], "bad_request");
}

#[test]
fn what_would_be_moved_or_lost_is_refused() {
    let mut desk = Desk::new("# Title\n\n- a\n  - b\n");
    let (title, a) = (desk.id("# Title"), desk.id("- a"));
    let done = desk.edit(json!([
        { "op": "insert", "at": "end", "block": { "type": "column_list" } },
    ]));
    let list = done["inserted"][0].clone();
    let done = desk.edit(json!([
        { "op": "insert", "into": list, "block": { "type": "column" } },
        { "op": "insert", "into": list, "block": { "type": "column" } },
    ]));
    let column = done["inserted"][0].clone();
    desk.edit(json!([{ "op": "insert", "into": column, "markdown": "inside" }]));
    let new = |block: Value| json!({ "op": "insert", "at": "end", "block": block });
    let cases = [
        (json!({ "op": "set_type", "id": column, "type": "paragraph" }), "does not go inside"),
        (json!({ "op": "set_type", "id": list, "type": "paragraph" }), "only goes inside"),
        (json!({ "op": "set_type", "id": a, "type": "divider" }), "does not go inside"),
        (json!({ "op": "set_type", "id": title, "type": "divider" }), "no text"),
        (json!({ "op": "set_type", "id": title, "type": "column" }), "only goes inside"),
        (json!({ "op": "move", "id": column, "at": "end" }), "only goes inside"),
        (new(json!({ "type": "column" })), "only goes inside"),
        (new(json!({ "type": "divider", "text": "Summary" })), "no text"),
        (new(json!({ "type": "table", "text": "Summary" })), "no text"),
        (new(json!({ "type": "heading", "props": { "level": "two" } })), "level"),
        (new(json!({ "type": "heading", "props": { "$version": 99 } })), "$version"),
    ];
    for (operation, says) in cases {
        let why = desk.refused(json!([operation.clone()]));
        assert_eq!(why.code, Code::Refused, "{operation}: {why}");
        assert!(why.message.contains(says), "{operation}: {why}");
    }
}

#[test]
fn a_table_over_a_page_shows_its_first_cells() {
    let cell = "word ".repeat(1_000);
    let row = format!("| {} | b |\n", cell.trim_end());
    let mut desk = Desk::new(&format!("| h | i |\n| - | - |\n{}", row.repeat(60)));
    let read = desk.read(json!({}));
    let table = &read["blocks"][0];
    assert!(table["text"].as_str().unwrap().starts_with("h\ti\nword word"));
    assert_eq!((&table["cut"]["rows"], &table["cut"]["columns"]), (&json!(61), &json!(2)));
}

#[test]
fn a_fence_that_names_a_block_makes_a_new_one() {
    let mut desk = Desk::new("");
    desk.edit(
        json!([{ "op": "insert", "at": "start", "block": { "type": "callout", "text": "note" } }]),
    );
    let copy = desk.read(json!({}))["blocks"][0]["markdown"].clone();
    desk.edit(json!([{ "op": "insert", "at": "end", "markdown": copy }]));
    let read = desk.read(json!({ "format": "json" }));
    let blocks = read["blocks"].as_array().unwrap();
    let callouts: Vec<_> = blocks.iter().filter(|b| b["type"] == "callout").collect();
    assert_eq!(callouts.len(), 2);
    assert_ne!(callouts[0]["id"], callouts[1]["id"]);
}

#[test]
fn a_stream_writes_as_it_comes_and_is_one_step() {
    let mut desk = Desk::new("start\n");
    let opened = desk.call("doc.stream", json!({ "action": "open", "at": "end" })).unwrap();
    for piece in ["One ", "", "two ", "e", "\u{301}."] {
        desk.call("doc.stream", json!({ "action": "append", "text": piece })).unwrap();
    }
    assert_eq!(desk.markdown(), "start\n\nOne two e\u{301}.\n");
    let closed = desk.call("doc.stream", json!({ "action": "close" })).unwrap();
    assert_eq!(closed["closed"], true);
    let late = desk.call("doc.stream", json!({ "action": "append", "text": "x" })).unwrap_err();
    assert_eq!(late.code, Code::NotOpen);
    desk.session.undo();
    let read = to_markdown(&desk.session.read());
    assert!(!read.contains("One"), "{read}");
    desk.session.redo();
    let bytes = desk.session.store().export_since(&desk.page.version()).unwrap();
    desk.page.import(&bytes).unwrap();

    // At the end of a block that is there, until it is deleted.
    let id = opened["id"].clone();
    desk.call("doc.stream", json!({ "action": "open", "id": id })).unwrap();
    desk.call("doc.stream", json!({ "action": "append", "text": " More" })).unwrap();
    assert!(desk.markdown().ends_with("two e\u{301}. More\n"));
    desk.edit(json!([{ "op": "delete", "id": id }]));
    let gone = desk.call("doc.stream", json!({ "action": "append", "text": "x" })).unwrap_err();
    assert_eq!(gone.code, Code::NotOpen);
    for bad in [
        json!({ "action": "open", "at": "end", "type": "divider" }),
        json!({ "action": "open", "id": id }),
    ] {
        assert!(desk.call("doc.stream", bad).is_err());
    }
    let both = json!({ "action": "open", "at": "end", "id": id });
    assert_eq!(desk.call("doc.stream", both).unwrap_err().code, Code::BadRequest);
}
