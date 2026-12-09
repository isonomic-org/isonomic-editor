// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use editor_formats as fmt;
use editor_model::{Limits, SeqIds};
use editor_qa::{Rng, Session, fingerprint, registry};

fn random_doc(seed: u64, steps: usize) -> Session {
    let mut rng = Rng::new(seed);
    let mut session = Session::new(1);
    for _ in 0..steps {
        session.act(&mut rng);
    }
    session
}

/// The canonical JSON form reads back to the same document.
#[test]
fn json_round_trips_random_documents() {
    for seed in 1..=20 {
        let doc = random_doc(seed, 120).doc();
        let text = fmt::to_json_string(&doc);
        let back = fmt::from_json(&text, registry(), Limits::default()).expect("reads");
        assert_eq!(fingerprint(&back), fingerprint(&doc), "seed {seed}");
    }
}

/// Markdown written from a document reads back to a document that
/// writes the same Markdown again.
#[test]
fn markdown_is_stable_after_one_round_trip() {
    for seed in 1..=20 {
        let doc = random_doc(seed, 120).doc();
        let once = fmt::to_markdown(&doc);
        let read = fmt::from_markdown(&once, registry(), &mut SeqIds::new(9));
        let twice = fmt::to_markdown(&read);
        let read = fmt::from_markdown(&twice, registry(), &mut SeqIds::new(9));
        let thrice = fmt::to_markdown(&read);
        assert_eq!(twice, thrice, "seed {seed}: markdown keeps changing");
    }
}

/// Every writer and reader takes any document or text without a panic.
#[test]
fn writers_and_readers_take_anything() {
    let mut rng = Rng::new(5);
    for seed in 1..=10 {
        let doc = random_doc(seed, 80).doc();
        let _ = fmt::to_html(&doc);
        let plain = fmt::to_plain_text(&doc);
        let _ = fmt::from_plain_text(&plain, registry(), &mut SeqIds::new(3));
        let pieces = [
            "#",
            "*",
            "_",
            "`",
            "```",
            "\n",
            "- ",
            "1. ",
            "> ",
            "[",
            "](",
            ")",
            "\\",
            "~~",
            "e\u{301}",
            "\u{1F1EB}",
        ];
        let noise = rng.text(&pieces, 400);
        let _ = fmt::from_markdown(&noise, registry(), &mut SeqIds::new(4));
        let _ = fmt::from_json(&noise, registry(), Limits::default());
    }
}

/// A paragraph longer than the text limit is kept, cut to the limit,
/// rather than dropped without a word.
#[test]
fn an_over_long_paragraph_is_truncated_not_dropped() {
    let long = "x".repeat(Limits::default().text_bytes + 10);
    let text = format!("before\n\n{long}\n\nafter");
    let doc = fmt::from_markdown(&text, registry(), &mut SeqIds::new(2));
    assert_eq!(doc.len(), 3, "markdown kept {} of 3 paragraphs", doc.len());
    let doc = fmt::from_plain_text(&text, registry(), &mut SeqIds::new(2));
    assert!(
        doc.flat().iter().any(|id| doc.get(*id).unwrap().content.len() > 1000),
        "plain text dropped the long line"
    );
}

/// The cut falls on a grapheme boundary, never inside a cluster.
#[test]
fn an_over_long_paragraph_is_cut_on_a_grapheme_boundary() {
    let limit = Limits::default().text_bytes;
    // "e" + combining acute: three bytes per grapheme, so the limit
    // falls inside one.
    let long = "e\u{301}".repeat(limit / 3 + 10);
    for doc in [
        fmt::from_markdown(&long, registry(), &mut SeqIds::new(2)),
        fmt::from_plain_text(&long, registry(), &mut SeqIds::new(2)),
    ] {
        assert_eq!(doc.len(), 1);
        let block = doc.get(doc.root()[0]).unwrap();
        let text = block.content.text();
        assert!(text.len() <= limit && text.len() > limit - 3, "{}", text.len());
        assert!(text.ends_with("e\u{301}"));
    }
}
