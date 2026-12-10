// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Dates in text through the formats: canonical JSON keeps them
//! exactly; Markdown writes `@2026-12-09` and reads it back where it
//! is unambiguous; HTML writes a `time` element and plain text the
//! readable form.

mod common;

use common::{ids, registry};
use editor_formats::{
    MarkdownMode, from_json, from_markdown, sanitize_html, to_html, to_json_string, to_markdown,
    to_markdown_with, to_plain_text,
};
use editor_model::{
    BlockDraft, Date, Document, InlineText, Limits, Mark, Marks, Op, PropValue, SeqIds, date_atom,
    date_of, kinds,
};

fn day() -> Date {
    Date::day(2026, 12, 9).unwrap()
}

/// A document of one paragraph made of `parts`.
fn paragraph(parts: &[InlineText]) -> Document {
    let mut doc = Document::new(registry());
    let mut block = BlockDraft::new(editor_model::BlockId(1), kinds::PARAGRAPH);
    for part in parts {
        block.text.append(part);
    }
    doc.apply(&Op::InsertBlock { parent: None, index: 0, block }).unwrap();
    doc
}

fn text(s: &str) -> InlineText {
    InlineText::plain(s)
}

fn date(date: Date) -> InlineText {
    InlineText::atom(date_atom(date), Marks::default())
}

/// The dates in the first block, in order.
fn dates(doc: &Document) -> Vec<Date> {
    let id = doc.root()[0];
    let editor_model::Content::Inline(text) = &doc.get(id).unwrap().content else { return vec![] };
    text.spans().filter_map(|(_, run)| run.atom.as_ref().and_then(date_of)).collect()
}

fn read_md(markdown: &str) -> Document {
    from_markdown(markdown, registry(), &mut SeqIds::new(10))
}

#[test]
fn canonical_json_keeps_a_date_exactly() {
    let timed = day().at(9, 30).unwrap();
    let doc = paragraph(&[text("On "), date(day()), text(" at "), date(timed)]);
    let json = to_json_string(&doc);
    let back = from_json(&json, registry(), Limits::default()).unwrap();
    assert_eq!(to_json_string(&back), json);
    assert_eq!(dates(&back), [day(), timed]);
    assert_eq!(ids(&back), ids(&doc));
}

#[test]
fn markdown_writes_dates_and_reads_them_back() {
    let timed = day().at(14, 30).unwrap();
    let doc = paragraph(&[text("Due "), date(day()), text(", then ("), date(timed), text(").")]);
    for mode in [MarkdownMode::Lossless, MarkdownMode::Readable] {
        let written = to_markdown_with(&doc, mode, &editor_formats::FormSet::default());
        assert_eq!(written, "Due @2026-12-09, then (@2026-12-09T14:30).\n");
        assert_eq!(dates(&read_md(&written)), [day(), timed]);
    }
    let bold = paragraph(&[InlineText::atom(date_atom(day()), Marks::default().with(Mark::Bold))]);
    assert_eq!(to_markdown(&bold), "**@2026-12-09**\n");
    assert_eq!(dates(&read_md("**@2026-12-09**")), [day()]);
}

#[test]
fn text_that_looks_like_a_date_stays_text() {
    for typed in ["@2026-12-09", "x @2026-12-09T10:00 y", "(@2026-12-09)"] {
        let doc = paragraph(&[text(typed)]);
        let written = to_markdown(&doc);
        assert!(written.contains("\\@2026"), "{written}");
        let back = read_md(&written);
        assert!(dates(&back).is_empty(), "{typed:?} read back as a date");
        assert_eq!(to_markdown(&back), written);
    }
    // Where no date would be read, nothing is escaped.
    for typed in ["a@2026-12-09", "@2026-13-09", "@2026-12-09x", "mail@host"] {
        assert_eq!(to_markdown(&paragraph(&[text(typed)])), format!("{typed}\n"));
        assert!(dates(&read_md(typed)).is_empty(), "{typed:?}");
    }
    assert!(dates(&read_md("`@2026-12-09`")).is_empty(), "code is text");
    assert!(dates(&read_md("\\@2026-12-09")).is_empty(), "an escape is text");
}

#[test]
fn a_date_against_a_letter_reads_back_as_text() {
    // Written as it is; there is no way to keep it a date in Markdown.
    let doc = paragraph(&[date(day()), text("x")]);
    assert_eq!(to_markdown(&doc), "@2026-12-09x\n");
    assert!(dates(&read_md("@2026-12-09x")).is_empty());
}

#[test]
fn html_writes_a_time_and_plain_text_the_readable_form() {
    let timed = day().at(8, 5).unwrap();
    let doc = paragraph(&[text("On "), date(day()), text(" & "), date(timed)]);
    let html = to_html(&doc);
    let expected = "<time datetime=\"2026-12-09\">9 Dec 2026</time> &amp; \
                    <time datetime=\"2026-12-09T08:05\">9 Dec 2026, 08:05</time>";
    assert!(html.contains(expected), "{html}");
    assert_eq!(sanitize_html(&html), html, "the allow-list keeps it");
    let forged = "<time datetime=\"tomorrow\" onclick=\"x\">9 Dec</time>";
    assert_eq!(sanitize_html(forged), "<time>9 Dec</time>");
    assert_eq!(to_plain_text(&doc), "On 9 Dec 2026 & 9 Dec 2026, 08:05\n");
}

#[test]
fn a_damaged_date_is_written_as_a_mention() {
    let mut atom = date_atom(day());
    atom.attrs.insert("id".to_owned(), PropValue::Text("someday".to_owned()));
    let doc = paragraph(&[InlineText::atom(atom.clone(), Marks::default())]);
    assert_eq!(to_markdown(&doc), "@9 Dec 2026\n", "its saved label");
    assert!(!to_html(&doc).contains("<time"));
    assert_eq!(to_plain_text(&doc), "\n", "no atom in plain text");
    atom.attrs.clear();
    let bare = paragraph(&[InlineText::atom(atom, Marks::default())]);
    assert_eq!(to_markdown(&bare), "@mention\n");
}

#[test]
fn typed_text_never_reads_back_as_a_date() {
    // 3,000 seeded texts of date-like pieces, written and read again,
    // around one date and around two side by side. The text next to a
    // date is held off by a space or a bracket: a date against a letter
    // or a digit reads back as text, a documented limit, and is left
    // out here on purpose.
    let pieces = ["@", "2026-12-09", "T10:00", "x", " ", "*", "_", "\\", "-", "(", "`", "é"];
    let mut seed: u64 = 0x2026_1209;
    let mut next = |n: usize| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) as usize % n
    };
    for _ in 0..3_000 {
        let len = 1 + next(8);
        // Held between brackets: a paragraph's text is read without
        // the spaces at its ends, which has nothing to do with dates.
        let inner: String = (0..len).map(|_| pieces[next(pieces.len())]).collect();
        let typed = format!("({inner})");
        let doc = paragraph(&[text(&typed), date(day()), text(&typed)]);
        let written = to_markdown(&doc);
        let back = read_md(&written);
        assert!(dates(&back).len() <= 1, "{typed:?} gained a date");
        assert_eq!(to_markdown(&back), written, "{typed:?}: written twice the same");
        let (open, close) = (text(&format!("({inner} ")), text(&format!("@{inner})")));
        let two = paragraph(&[open, date(day()), date(day()), close]);
        let written = to_markdown(&two);
        let back = read_md(&written);
        assert!(dates(&back).len() <= 2, "{inner:?} beside two dates gained a date");
        assert_eq!(to_markdown(&back), written, "{inner:?}: two dates written twice the same");
        let alone = to_markdown(&paragraph(&[text(&typed)]));
        let back = read_md(&alone);
        assert!(dates(&back).is_empty(), "{typed:?}");
        assert_eq!(to_markdown(&back), alone, "{typed:?}: written twice the same");
    }
}

#[test]
fn dates_side_by_side_stay_apart() {
    let timed = day().at(7, 0).unwrap();
    let next = day().add_days(1).unwrap();
    let doc = paragraph(&[date(day()), date(timed), date(next), text("@2026-12-09")]);
    let written = to_markdown(&doc);
    assert_eq!(written, "@2026-12-09@2026-12-09T07:00@2026-12-10\\@2026-12-09\n");
    let back = read_md(&written);
    assert_eq!(dates(&back), [day(), timed, next], "three dates, then text");
    assert_eq!(to_markdown(&back), written, "written twice the same");
    // Not after a date, an `@` after a digit is text.
    assert!(dates(&read_md("9@2026-12-09")).is_empty());
}
