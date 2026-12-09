// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The fit rule: whatever a table holds, the lossless Markdown reads
//! back as the same table but for its IDs, as a pipe table when it
//! fits and as a tagged fence when it does not.

use editor_formats::to_markdown;
use editor_model::*;

use crate::markdown::Seeded;
use crate::support::*;

fn random_text(rng: &mut Seeded) -> InlineText {
    let pieces =
        ["a", "|", "\\", "`", "*", "_", " ", "<br>", "\n", "-", ":", "é", "[x](y)", "~", "=", "#"];
    let source: String = (0..rng.below(6)).map(|_| pieces[rng.below(pieces.len())]).collect();
    let mut text = InlineText::plain(&source);
    if !source.is_empty() && rng.below(3) == 0 {
        let kinds = [MarkKind::Bold, MarkKind::Italic, MarkKind::Code, MarkKind::Strike];
        let kind = kinds[rng.below(kinds.len())];
        let end = source.char_indices().map(|(at, _)| at).nth(1).unwrap_or(source.len());
        let _ = text.add_mark(0..end, &Mark::new(kind, None));
    }
    text
}

#[test]
fn every_table_reads_back_from_lossless_markdown() {
    let mut rng = Seeded(0xf17_7ab1e);
    let (mut pipes, mut fences) = (0, 0);
    for case in 0..1500 {
        let (rows, cols) = (1 + rng.below(3), 1 + rng.below(3));
        let aligns = [None, Some(Align::Left), Some(Align::Center), Some(Align::Right)];
        let columns: Vec<Column> = (0..cols)
            .map(|c| {
                let mut column = Column::new(ColumnId(200 + c as u128));
                column.align = aligns[rng.below(4)];
                column
            })
            .collect();
        let row_ids: Vec<RowId> = (0..rows).map(|r| RowId(100 + r as u128)).collect();
        let mut draft = TableDraft::new(row_ids.clone(), columns.clone());
        for row in &row_ids {
            for column in &columns {
                let text = random_text(&mut rng);
                if !text.is_empty() {
                    draft = draft.cell(CellKey::new(*row, column.id), text);
                }
            }
        }
        let mut doc = Document::new(tables());
        let block = BlockDraft::new(TABLE, "table").table(draft);
        doc.apply(&Op::InsertBlock { parent: None, index: 0, block }).unwrap();
        let text = to_markdown(&doc);
        if text.starts_with('|') {
            pipes += 1
        } else {
            fences += 1
        }
        let back = from_md(&text);
        let (table, read) = (table(&doc, TABLE), only_table(&back));
        assert_eq!(read.rows().len(), table.rows().len(), "case {case}: {text}");
        let aligns = |t: &Table| t.columns().iter().map(|c| c.align).collect::<Vec<_>>();
        assert_eq!(aligns(read), aligns(table), "case {case}: {text}");
        for (r, row) in table.rows().iter().enumerate() {
            for (c, column) in table.columns().iter().enumerate() {
                let key = CellKey::new(read.rows()[r], read.columns()[c].id);
                let empty = InlineText::new();
                let want = table.cell(CellKey::new(*row, column.id)).unwrap_or(&empty);
                assert_eq!(read.cell(key).unwrap_or(&empty), want, "case {case}: {text}");
            }
        }
        assert_eq!(to_markdown(&back).starts_with('|'), text.starts_with('|'), "case {case}");
    }
    assert!(pipes > 300 && fences > 300, "both forms are tried: {pipes} {fences}");
}
