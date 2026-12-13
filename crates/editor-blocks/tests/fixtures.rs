// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fixture replay for the Markdown reader and writer, paste, input
//! rules and HTML export. The cases live in `corpus/fixtures/<area>/`;
//! `replay/mod.rs` describes the format. Set `UPDATE_GOLDEN=1` to write
//! the expected outputs anew after an intended change.

mod replay;

use std::sync::Arc;

use editor_blocks::standard_registry;
use editor_commands as cmd;
use editor_formats::{from_json, from_markdown, to_html, to_markdown};
use editor_model::*;
use editor_store::Store;
use replay::{open, outline, replay, sections};

/// The standard set, which has the `table` type.
fn registry() -> Arc<Registry> {
    Arc::new(standard_registry())
}

/// The standard set without its `table` type.
fn without_tables() -> Arc<Registry> {
    let specs = editor_blocks::standard().into_iter().filter(|spec| spec.name() != "table");
    Arc::new(editor_blocks::registry_of(&specs.collect::<Vec<_>>()))
}

fn read(ext: &str, source: &str) -> Document {
    let registry = registry();
    match ext {
        "json" => from_json(source, registry, Limits::default()).expect("the case is a document"),
        _ => from_markdown(source, registry, &mut SeqIds::new(1)),
    }
}

/// Markdown in: the tree the reader makes.
#[test]
fn markdown_in() {
    replay("markdown-in", &["md"], "tree", |ext, source| outline(&read(ext, source), None));
}

/// Markdown in without a table type: every case but the tables reads
/// as it does with one, so the table type changes nothing else.
#[test]
fn markdown_in_without_a_table_type() {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../corpus/fixtures/markdown-in");
    let mut read = 0;
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap().to_owned();
        let Some(case) = name.strip_suffix(".md").filter(|case| !case.starts_with("table-")) else {
            continue;
        };
        let source = std::fs::read_to_string(&path).unwrap();
        let doc = from_markdown(&source, without_tables(), &mut SeqIds::new(1));
        let expected = std::fs::read_to_string(dir.join(format!("{case}.tree"))).unwrap();
        assert_eq!(outline(&doc, None), expected, "{case}");
        read += 1;
    }
    assert!(read > 20, "the cases were found");
}

/// Markdown out: the text the writer makes. Reading it back must give
/// the same tree, and writing that again the same text; when it does
/// not, the output says what it reads back as.
#[test]
fn markdown_out() {
    replay("markdown-out", &["md", "json"], "out.md", |ext, source| {
        let doc = read(ext, source);
        let written = to_markdown(&doc);
        let again = read("md", &written);
        let mut out = written.clone();
        if outline(&again, None) != outline(&doc, None) {
            out.push_str(&format!("\n==== reads back as\n{}", outline(&again, None)));
        } else if to_markdown(&again) != written {
            out.push_str(&format!("\n==== writes again as\n{}", to_markdown(&again)));
        }
        out
    });
}

/// HTML out: the HTML the exporter writes.
#[test]
fn html_out() {
    replay("html-out", &["md", "json"], "html", |ext, source| to_html(&read(ext, source)));
}

/// HTML in: the tree the HTML reader makes.
#[test]
fn html_in() {
    replay("html-in", &["html"], "tree", |_, source| {
        outline(&editor_formats::from_html(source, registry(), &mut SeqIds::new(1)), None)
    });
}

/// Applies a command's transaction and moves the selection with it.
fn run(store: &mut Store, selection: &mut Selection, tx: Option<Transaction>) -> bool {
    let Some(tx) = tx else { return false };
    if store.apply(&tx, Some(selection)).is_err() {
        return false;
    }
    if let Some(next) = tx.selection {
        *selection = next;
    }
    true
}

/// The body of a section, without the line end that closes the file.
fn body(text: &str) -> &str {
    text.strip_suffix('\n').unwrap_or(text)
}

/// Paste: a starting document with its selection, then a section
/// `markdown` or `plain` with the pasted text. The output is the tree
/// after the paste, with the selection.
#[test]
fn paste() {
    replay("paste", &["paste"], "tree", |_, source| {
        let (start, rest) = sections(source);
        let (mut store, selection) = open(&start);
        let mut selection = selection.expect("the case marks a selection");
        let [(how, text)] = rest.as_slice() else { panic!("one section to paste") };
        let doc = store.snapshot();
        let registry = doc.registry().clone();
        // As the editor does: in a code block the text goes in as written.
        let tx = if selection.table().is_some() {
            // In a table, as the editor does (B41).
            match (how.as_str(), cmd::tab_grid(body(text))) {
                ("plain", _) => cmd::table_paste_plain(&doc, &selection, body(text)),
                (_, Some(grid)) => cmd::table_paste_grid(&doc, &selection, &grid, store.ids()),
                _ => {
                    let fragment = from_markdown(body(text), registry, store.ids());
                    cmd::table_paste(&doc, &selection, &fragment, store.ids())
                }
            }
        } else if cmd::pastes_as_written(&doc, &selection) {
            cmd::paste_as_written(&doc, &selection, body(text))
        } else {
            let fragment = match how.as_str() {
                "markdown" => from_markdown(body(text), registry, store.ids()),
                "plain" => editor_formats::from_plain_text(body(text), registry, store.ids()),
                other => panic!("unknown paste {other}"),
            };
            cmd::insert_fragment(&doc, &selection, &fragment, store.ids())
        };
        let mut out = String::new();
        if !run(&mut store, &mut selection, tx) {
            out.push_str("nothing pasted\n");
        }
        out + &outline(&store.snapshot(), Some(&selection))
    });
}

/// Input rules: a starting document with its selection, then a section
/// `keys`. Each character is typed and the rules run after it, as in
/// the editor; `⏎` is Enter, `⌫` Backspace, `⇥` Tab, `⇤` Shift-Tab,
/// `↶` undo and `↷` redo. Line ends in `keys` are ignored.
#[test]
fn input_rules() {
    replay("input-rules", &["keys"], "tree", |_, source| {
        let (start, rest) = sections(source);
        let (mut store, selection) = open(&start);
        let mut selection = selection.expect("the case marks a selection");
        let [(how, keys)] = rest.as_slice() else { panic!("one section of keys") };
        assert_eq!(how, "keys");
        for key in keys.chars().filter(|c| *c != '\n') {
            let doc = store.snapshot();
            let s = &selection;
            let tx = match key {
                '⏎' => cmd::split_block(&doc, s, store.ids()),
                '⌫' => cmd::delete_backward(&doc, s, cmd::Unit::Grapheme),
                '⇥' => cmd::indent(&doc, s),
                '⇤' => cmd::outdent(&doc, s),
                '↶' | '↷' => {
                    let done = if key == '↶' { store.undo() } else { store.redo() };
                    if let Some(selected) = done.and_then(|d| d.selection) {
                        selection = selected;
                    }
                    continue;
                }
                ch => {
                    let mut buffer = [0; 4];
                    let tx = cmd::insert_text(&doc, s, ch.encode_utf8(&mut buffer), None);
                    run(&mut store, &mut selection, tx);
                    let doc = store.snapshot();
                    cmd::input_rule(&doc, &selection, store.ids())
                }
            };
            run(&mut store, &mut selection, tx);
        }
        outline(&store.snapshot(), Some(&selection))
    });
}
