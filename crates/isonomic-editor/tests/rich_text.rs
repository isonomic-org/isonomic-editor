// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading rich text through `model::RichText`: stretches and their
//! marks, mark ranges across overlapping marks, inline atoms and their
//! attributes, in a block's text and in a table cell's.

use std::sync::Arc;

use editor_model::{
    Atom, BlockDraft, BlockSchema, ChildPolicy, ContentKind, Document, Mark, Marks, Op, Props,
    Registry, Run,
};
use isonomic_editor::extend::PropValue;
use isonomic_editor::model::{
    BlockId, CellKey, Column, ColumnId, InlineText, MarkKind, RichText, RowId, Span, TableDraft,
    kinds,
};

fn mention(label: &str) -> InlineText {
    let mut attrs = Props::new();
    attrs.insert("label".into(), PropValue::from(label));
    attrs.insert("id".into(), PropValue::from("u1"));
    InlineText::atom(Atom { kind: "mention".into(), attrs }, Marks::default())
}

fn marked(text: &str, marks: &[(std::ops::Range<usize>, Mark)]) -> InlineText {
    let mut inline = InlineText::plain(text);
    for (range, mark) in marks {
        inline.add_mark(range.clone(), mark).unwrap();
    }
    inline
}

fn summary(text: RichText<'_>) -> Vec<(String, Vec<MarkKind>)> {
    text.spans().map(|span| (span.text().to_owned(), span.marks().collect())).collect()
}

#[test]
fn empty_text_has_no_spans_atoms_or_ranges() {
    let empty = InlineText::new();
    let text = RichText::new(&empty);
    assert!(text.is_empty());
    assert_eq!(text.len(), 0);
    assert_eq!(text.text(), "");
    assert_eq!(text.spans().count(), 0);
    assert_eq!(text.atoms().count(), 0);
    assert_eq!(text.ranges(MarkKind::Bold).count(), 0);
}

#[test]
fn plain_text_is_one_plain_span() {
    let inline = InlineText::plain("hello");
    let spans: Vec<Span<'_>> = RichText::new(&inline).spans().collect();
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0].range(), 0..5);
    assert!(spans[0].is_plain());
    assert!(spans[0].atom().is_none());
    assert_eq!(spans[0].value(MarkKind::Link), None);
}

#[test]
fn overlapping_marks_split_spans_and_join_in_ranges() {
    // bold over "one two", italic over "two three".
    let inline = marked("one two three", &[(0..7, Mark::Bold), (4..13, Mark::Italic)]);
    let text = RichText::new(&inline);
    assert_eq!(
        summary(text),
        vec![
            ("one ".into(), vec![MarkKind::Bold]),
            ("two".into(), vec![MarkKind::Bold, MarkKind::Italic]),
            (" three".into(), vec![MarkKind::Italic]),
        ]
    );
    assert_eq!(text.ranges(MarkKind::Bold).collect::<Vec<_>>(), vec![(0..7, None)]);
    assert_eq!(text.ranges(MarkKind::Italic).collect::<Vec<_>>(), vec![(4..13, None)]);
    assert_eq!(text.ranges(MarkKind::Code).count(), 0);
}

#[test]
fn valued_marks_give_their_values_and_split_where_they_differ() {
    let inline = marked(
        "a b c",
        &[
            (0..3, Mark::Link("https://one.example".into())),
            (4..5, Mark::Link("https://two.example".into())),
            (0..5, Mark::Color("red".into())),
        ],
    );
    let text = RichText::new(&inline);
    let links: Vec<_> = text.ranges(MarkKind::Link).collect();
    assert_eq!(
        links,
        vec![(0..3, Some("https://one.example")), (4..5, Some("https://two.example"))]
    );
    assert_eq!(text.ranges(MarkKind::Color).collect::<Vec<_>>(), vec![(0..5, Some("red"))]);
    let first = text.spans().next().unwrap();
    assert!(first.has(MarkKind::Link));
    assert_eq!(first.value(MarkKind::Bold), None, "bold carries no value");
}

#[test]
fn emoji_and_combining_marks_keep_whole_graphemes() {
    let word = "e\u{301}👍🏽x";
    let accent = "e\u{301}".len();
    let thumb = accent + "👍🏽".len();
    let inline = marked(word, &[(accent..thumb, Mark::Bold)]);
    let text = RichText::new(&inline);
    let spans: Vec<_> = text.spans().map(|span| (span.range(), span.text())).collect();
    assert_eq!(
        spans,
        vec![(0..accent, "e\u{301}"), (accent..thumb, "👍🏽"), (thumb..word.len(), "x")]
    );
    for span in text.spans() {
        assert_eq!(&text.text()[span.range()], span.text());
    }
}

#[test]
fn atoms_at_the_ends_of_the_text_are_read_with_their_attributes() {
    let mut inline = mention("Ada");
    inline.append(&InlineText::plain(" and "));
    let mut last = mention("Grace");
    last.add_mark(0..last.len(), &Mark::Bold).unwrap();
    inline.append(&last);
    let text = RichText::new(&inline);
    let atoms: Vec<_> = text.atoms().collect();
    assert_eq!(atoms.len(), 2);
    assert_eq!(atoms[0].range(), 0..3);
    assert_eq!(atoms[0].kind(), "mention");
    assert_eq!(atoms[0].attr("label"), Some(&PropValue::from("Ada")));
    assert_eq!(atoms[0].attr("missing"), None);
    let names: Vec<&str> = atoms[0].attrs().map(|(name, _)| name).collect();
    assert_eq!(names, vec!["id", "label"]);
    assert_eq!(atoms[1].range(), 8..11);
    assert_eq!(atoms[1].range().end, text.len(), "the last atom ends the text");
    assert_eq!(&text.text()[atoms[1].range()], "\u{FFFC}");
    let spans: Vec<Span<'_>> = text.spans().collect();
    assert!(spans.last().unwrap().has(MarkKind::Bold), "an atom has marks too");
    assert_eq!(spans.iter().filter(|span| span.atom().is_some()).count(), 2);
}

#[test]
fn two_atoms_side_by_side_are_two_spans() {
    let mut inline = mention("A");
    inline.append(&mention("B"));
    let text = RichText::new(&inline);
    assert_eq!(text.spans().count(), 2);
    let labels: Vec<_> = text.atoms().filter_map(|atom| atom.attr("label")?.as_text()).collect();
    assert_eq!(labels, vec!["A", "B"]);
}

fn registry() -> Arc<Registry> {
    let mut registry = Registry::new();
    for (kind, content) in
        [(kinds::PARAGRAPH, ContentKind::Inline), (kinds::CODE, ContentKind::Plain)]
    {
        registry.register(BlockSchema::new(kind, content, ChildPolicy::Any)).unwrap();
    }
    registry.register(BlockSchema::new("table", ContentKind::Table, ChildPolicy::None)).unwrap();
    Arc::new(registry)
}

#[test]
fn blocks_and_cells_are_read_alike() {
    let mut doc = Document::new(registry());
    let (row, column) = (RowId(1), ColumnId(2));
    let cell = CellKey::new(row, column);
    let table = TableDraft::new(vec![row, RowId(3)], vec![Column::new(column)])
        .cell(cell, marked("cell", &[(0..4, Mark::Italic)]));
    let blocks = [
        BlockDraft::new(BlockId(1), kinds::PARAGRAPH).text(marked("para", &[(0..2, Mark::Bold)])),
        BlockDraft::new(BlockId(2), kinds::CODE).text(InlineText::plain("let x;")),
        BlockDraft::new(BlockId(3), "table").table(table),
    ];
    for (index, block) in blocks.into_iter().enumerate() {
        doc.apply(&Op::InsertBlock { parent: None, index, block }).unwrap();
    }
    let para = RichText::of_block(doc.get(BlockId(1)).unwrap()).expect("rich text");
    assert_eq!(para.ranges(MarkKind::Bold).collect::<Vec<_>>(), vec![(0..2, None)]);
    assert!(RichText::of_block(doc.get(BlockId(2)).unwrap()).is_none(), "code is plain text");
    let table_block = doc.get(BlockId(3)).unwrap();
    assert!(RichText::of_block(table_block).is_none(), "a table has no text of its own");
    let found = table_block.content.table().unwrap();
    let in_cell = RichText::of_cell(found, cell).expect("a filled cell");
    assert_eq!(in_cell.text(), "cell");
    assert_eq!(in_cell.ranges(MarkKind::Italic).collect::<Vec<_>>(), vec![(0..4, None)]);
    assert!(RichText::of_cell(found, CellKey::new(RowId(3), column)).is_none(), "an empty cell");
    assert!(RichText::of_cell(found, CellKey::new(RowId(9), column)).is_none(), "no such cell");
}

/// A mark from elsewhere may end inside a grapheme; the reader reports
/// it on the character boundary it was given.
#[test]
fn a_mark_that_splits_a_grapheme_is_reported_as_given() {
    let text = "e\u{301}x".to_owned();
    let runs = vec![
        Run { len: 1, marks: Marks::default().with(Mark::Bold), atom: None },
        Run { len: 3, marks: Marks::default(), atom: None },
    ];
    let inline = InlineText::from_runs(text, runs).unwrap();
    let rich = RichText::new(&inline);
    let spans: Vec<_> = rich.spans().map(|s| (s.range(), s.text().to_owned())).collect();
    assert_eq!(spans, vec![(0..1, "e".to_owned()), (1..4, "\u{301}x".to_owned())]);
    let bold: Vec<_> = rich.ranges(MarkKind::Bold).collect();
    assert_eq!(bold, vec![(0..1, None)]);
}

/// Iterators borrow the text, not the reader they came from, so a helper
/// can return them.
fn bold_of(inline: &InlineText) -> impl Iterator<Item = (std::ops::Range<usize>, Option<&str>)> {
    RichText::new(inline).ranges(MarkKind::Bold)
}

fn first_marks(inline: &InlineText) -> Vec<MarkKind> {
    let span = RichText::new(inline).spans().next().unwrap();
    span.marks().collect()
}

#[test]
fn iterators_outlive_the_reader_they_came_from() {
    let inline = marked("bold", &[(0..4, Mark::Bold)]);
    assert_eq!(bold_of(&inline).collect::<Vec<_>>(), vec![(0..4, None)]);
    assert_eq!(first_marks(&inline), vec![MarkKind::Bold]);
}
