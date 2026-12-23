// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The bodies of the fuzz targets, one per input path: saved bytes,
//! updates from other replicas, Markdown, HTML, canonical JSON, plain
//! text, paste and import. Each takes any bytes, must not panic or
//! hang, and checks that what it made is a valid document. The
//! coverage-guided targets in `fuzz/` and the seeded `fuzz` test both
//! run them.

use editor_commands as cmd;
use editor_formats as formats;
use editor_model::{
    BlockDraft, Document, IdSource as _, InlineText, Intent, Limits, Op, Selection, SeqIds,
    Transaction, kinds,
};
use editor_store::{AgentSession, Store, SyncSession, raw_frame};

use crate::{Session, assert_valid, fingerprint, registry};

/// The limits the targets read under: the defaults with smaller
/// documents, so each run stays fast.
fn limits() -> Limits {
    Limits { blocks: 2_000, table_rows: 200, table_columns: 50, ..Limits::default() }
}

fn text(data: &[u8]) -> std::borrow::Cow<'_, str> {
    String::from_utf8_lossy(data)
}

/// Saved bytes: whatever opens is a valid document, saves, and opens
/// again as the same document.
pub fn load(data: &[u8]) {
    let Ok(mut store) = Store::open_with_limits(registry(), 1, data, limits()) else { return };
    // Bytes are taken as the replica holds them; repairs come with the
    // next edit, as in the app. Saving and reopening keeps them as is.
    let opened = store.snapshot();
    let bytes = store.export_snapshot().expect("an opened document saves");
    let again = Store::open_with_limits(registry(), 2, &bytes, limits()).expect("saved reopens");
    assert_eq!(fingerprint(&again.snapshot()), fingerprint(&opened), "reopened differs");
    // An edit after opening leaves a valid document where it touched.
    store.set_normalizer(editor_blocks::normalizer());
    let first = store.ids().next_id();
    let block = BlockDraft::new(first, kinds::PARAGRAPH);
    let op = Op::InsertBlock { parent: None, index: 0, block };
    let tx = Transaction::new(Intent::Command).op(op);
    let _ = store.apply(&tx, None);
    let _ = store.export_snapshot();
}

/// Updates from another replica, taken into a document with text:
/// whatever is taken in leaves a valid document, and undo is safe.
pub fn update(data: &[u8]) {
    let mut session = Session::with_limits(1, limits());
    session.type_text("Some text");
    let _ = session.store.import(data);
    assert_valid(&session.doc(), "after an update");
    session.undo();
    assert_valid(&session.doc(), "after undo");
}

/// A message from a hostile peer on the channel two honest replicas
/// share: the document stays valid, and the two still end the same.
pub fn sync(data: &[u8]) {
    let mut session = Session::with_limits(1, limits());
    session.type_text("Some text");
    let mut one = session.store;
    let bytes = one.export_snapshot().expect("saves");
    let mut two = Store::open_with_limits(registry(), 2, &bytes, limits()).expect("opens");
    let (mut a, mut b) = (SyncSession::new(&one, 1024, 0), SyncSession::new(&two, 1024, 0));
    let first = one.ids().next_id();
    let block = BlockDraft::new(first, kinds::PARAGRAPH);
    let op = Op::InsertBlock { parent: None, index: 0, block };
    let hostile = raw_frame(9, data);
    for turn in 0..40u64 {
        let now = turn * 2_000;
        if turn < 3 {
            let _ = a.receive_into(&mut one, &hostile, now);
        }
        if turn == 1 {
            let _ = one.apply(&Transaction::new(Intent::Command).op(op.clone()), None);
        }
        for frame in a.flush(&one, now).expect("flushes") {
            let _ = b.receive_into(&mut two, &frame, now);
        }
        for frame in b.flush(&two, now).expect("flushes") {
            let _ = a.receive_into(&mut one, &frame, now);
        }
        let _ = (a.next_flush(&one), a.state(&one));
    }
    assert_valid(&one.snapshot(), "after a hostile message");
    assert_eq!(fingerprint(&one.snapshot()), fingerprint(&two.snapshot()), "out of step");
}

/// A tool call: the first byte picks the tool and the rest is its
/// arguments. The document stays valid, a refusal changes nothing, and
/// the update brings another replica to the same document.
pub fn service(data: &[u8]) {
    let Some((tool, args)) = data.split_first() else { return };
    let mut page = Store::with_limits(registry(), 1, limits());
    page.set_normalizer(editor_blocks::normalizer());
    for (index, kind) in [kinds::PARAGRAPH, kinds::TODO, kinds::CODE].iter().enumerate() {
        let block = BlockDraft::new(page.ids().next_id(), kind).text(InlineText::plain("one two"));
        let op = Op::InsertBlock { parent: None, index, block };
        page.apply(&Transaction::new(Intent::Command).op(op), None).expect("fits");
    }
    let mut session = AgentSession::start("fuzz", &page, 2).expect("starts");
    session.store_mut().set_normalizer(editor_blocks::normalizer());
    let tool = editor_service::TOOLS[usize::from(*tool) % editor_service::TOOLS.len()];
    for _ in 0..2 {
        let before = fingerprint(&session.read());
        let response = editor_service::serve_json(&mut session, tool.name, &text(args));
        assert_valid(&session.read(), "after a tool call");
        if response.answer.is_err() {
            assert_eq!(fingerprint(&session.read()), before, "a refusal changed the document");
        }
        if !response.update.is_empty() {
            page.import(&response.update).expect("the update merges");
        }
        assert_eq!(fingerprint(&page.snapshot()), fingerprint(&session.read()), "out of step");
    }
}

/// Markdown in and out: what is read is valid, and what it writes
/// reads again as a valid document.
pub fn markdown(data: &[u8]) {
    let mut ids = SeqIds::new(1);
    let Ok(read) = formats::from_markdown_with_limits(&text(data), registry(), &mut ids, limits())
    else {
        return;
    };
    assert_read(&read.doc, "read from Markdown");
    let written = formats::to_markdown(&read.doc);
    assert_read(&formats::from_markdown(&written, registry(), &mut ids), "written and read");
    let _ = formats::to_plain_text(&read.doc);
}

/// HTML in and out, and the allow-list: what is read is valid and
/// holds no unsafe link, and what it writes reads again.
pub fn html(data: &[u8]) {
    let source = text(data);
    let mut ids = SeqIds::new(1);
    let Ok(read) = formats::from_html_with_limits(&source, registry(), &mut ids, limits()) else {
        return;
    };
    assert_read(&read.doc, "read from HTML");
    for id in read.doc.flat() {
        let inline = read.doc.get(id).map(|block| block.content.to_inline()).unwrap_or_default();
        for run in inline.runs() {
            let link = run.marks.link.as_deref().unwrap_or("https://");
            let safe = ["https://", "http://", "mailto:"]
                .iter()
                .any(|s| link.get(..s.len()).is_some_and(|p| p.eq_ignore_ascii_case(s)));
            assert!(safe, "an unsafe link was read: {link:?}");
        }
    }
    let written = formats::to_html(&read.doc);
    assert_read(&formats::from_html(&written, registry(), &mut ids), "written and read");
    let clean = formats::sanitize_html(&source);
    assert!(!clean.to_ascii_lowercase().contains("<script"), "the allow-list let a script by");
}

/// Canonical JSON: whatever reads is valid and writes back to JSON that
/// reads again.
pub fn json(data: &[u8]) {
    let Ok(doc) = formats::from_json(&text(data), registry(), limits()) else { return };
    assert_read(&doc, "read from JSON");
    let written = formats::to_json_string(&doc);
    let again = formats::from_json(&written, registry(), limits()).expect("written JSON reads");
    assert_read(&again, "written and read");
}

/// Import from every format, as an app imports another app's export.
pub fn import(data: &[u8]) {
    let Some((&first, rest)) = data.split_first() else { return };
    let format = match first % 4 {
        0 => formats::Format::Markdown,
        1 => formats::Format::Html,
        2 => formats::Format::PlainText,
        _ => formats::Format::Json,
    };
    let mut ids = SeqIds::new(1);
    if let Ok(read) = formats::import(&text(rest), format, registry(), &mut ids, limits()) {
        assert_read(&read.doc, "imported");
    }
}

/// A paste into a document with a list, a code block and a table: the
/// first byte picks how the text is read and where it goes.
pub fn paste(data: &[u8]) {
    let Some((&first, rest)) = data.split_first() else { return };
    let mut session = Session::with_limits(1, limits());
    let start =
        "# Title\n\n- one\n  - two\n\n```\ncode\n```\n\n| a | b |\n| --- | --- |\n| c | d |\n";
    let doc = session.doc();
    let fragment = formats::from_markdown(start, registry(), session.store.ids());
    let caret = Selection::caret(doc.root()[0], 0);
    let tx = cmd::insert_fragment(&doc, &caret, &fragment, session.store.ids());
    session.run(tx);
    let doc = session.doc();
    let blocks = doc.flat();
    let at = blocks[usize::from(first >> 2) % blocks.len()];
    let held = doc.get(at).map(|block| block.content.to_inline()).unwrap_or_default();
    let offset = (usize::from(first) * 7) % (held.text().len() + 1);
    let offset = match editor_model::is_grapheme_boundary(held.text(), offset) {
        true => offset,
        false => 0,
    };
    session.selection = Selection::caret(at, offset);
    let pasted = text(rest);
    let tx = if cmd::pastes_as_written(&doc, &session.selection) {
        cmd::paste_as_written(&doc, &session.selection, &pasted)
    } else {
        let fragment = read_fragment(first % 4, &pasted, &mut session);
        let selection = session.selection.clone();
        fragment.and_then(|fragment| {
            cmd::insert_fragment(&doc, &selection, &fragment, session.store.ids())
        })
    };
    session.run(tx);
    assert_valid(&session.doc(), "after a paste");
    session.undo();
    assert_valid(&session.doc(), "after undoing the paste");
}

fn read_fragment(how: u8, pasted: &str, session: &mut Session) -> Option<Document> {
    let limits = session.doc().limits().clone();
    let ids = session.store.ids();
    match how {
        0 => {
            formats::from_markdown_with_limits(pasted, registry(), ids, limits).ok().map(|r| r.doc)
        }
        1 => formats::from_plain_text_with_limits(pasted, registry(), ids, limits)
            .ok()
            .map(|r| r.doc),
        2 => formats::from_html_with_limits(pasted, registry(), ids, limits).ok().map(|r| r.doc),
        _ => formats::from_json(pasted, registry(), limits).ok(),
    }
}

/// A fuzz target: takes any bytes, and panics only on a defect.
pub type Target = fn(&[u8]);

/// Every target by name, for the seeded test and the corpus check.
pub const TARGETS: &[(&str, Target)] = &[
    ("load", load),
    ("update", update),
    ("sync", sync),
    ("service", service),
    ("markdown", markdown),
    ("html", html),
    ("json", json),
    ("import", import),
    ("paste", paste),
];

/// What a reader makes is valid as a fragment: everything a document
/// must hold, except what only a whole document needs (an empty
/// paragraph at the end), which pasting or opening adds.
fn assert_read(doc: &Document, context: &str) {
    let end = doc.root().len();
    let all = editor_model::Changes { changed: doc.flat(), ..Default::default() };
    let repairs = cmd::normalize(doc, &all, &mut SeqIds::new(u64::MAX));
    let only_the_end = repairs
        .iter()
        .all(|op| matches!(op, Op::InsertBlock { parent: None, index, .. } if *index == end));
    let found: Vec<String> = crate::problems(doc)
        .into_iter()
        .filter(|problem| {
            !(problem == "no blocks"
                || problem == "last block has no text"
                || (only_the_end && problem.starts_with("normalization is not a no-op")))
        })
        .collect();
    assert!(found.is_empty(), "{context}: {found:#?}");
}
