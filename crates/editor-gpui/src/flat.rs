// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The flat rows of the row index (B38): a row is a block, or a table
//! and one of its rows. A table is one unit to the selection and one
//! row of the index per table row, so the index that virtualizes long
//! documents virtualizes long tables too.

use std::collections::HashMap;
use std::rc::Rc;

use editor_model::{BlockId, Document, RowId, Table};

/// One row of the index.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Flat {
    pub block: BlockId,
    /// The table row it draws; `None` for any other block, and for the
    /// one row of a table with no rows or no columns.
    pub row: Option<RowId>,
}

impl Flat {
    pub fn block(block: BlockId) -> Self {
        Self { block, row: None }
    }
}

/// The table a block draws as rows: a block of a known type whose
/// content is a table. A table block read as unknown (B36, rule 6) is
/// drawn as one unknown row.
pub(crate) fn drawn_table(doc: &Document, id: BlockId) -> Option<&Table> {
    let block = doc.get(id)?;
    if !doc.registry().is_known(&block.kind) {
        return None;
    }
    block.content.table()
}

/// The flat rows of each table, kept while its list of rows is the same,
/// so that typing in a cell, here or on another replica, lists no rows.
#[derive(Default)]
pub(crate) struct TableRows {
    kept: HashMap<BlockId, Listed>,
}

/// A table's rows as last listed: its list of rows, whether it had no
/// rows or no columns, and its flat rows.
struct Listed {
    rows: Vec<RowId>,
    empty: bool,
    flats: Rc<[Flat]>,
}

impl TableRows {
    /// The flat rows of `table`, block `id`, adding the rows listed
    /// again to `listed`.
    pub fn of(&mut self, id: BlockId, table: &Table, listed: &mut usize) -> Rc<[Flat]> {
        let empty = table.rows().is_empty() || table.columns().is_empty();
        if let Some(listed) = self.kept.get(&id)
            && listed.empty == empty
            && listed.rows.as_slice() == table.rows()
        {
            return listed.flats.clone();
        }
        let flats: Rc<[Flat]> = match empty {
            true => Rc::from([Flat::block(id)]),
            false => {
                *listed += table.rows().len();
                table.rows().iter().map(|row| Flat { block: id, row: Some(*row) }).collect()
            }
        };
        let listed = Listed { rows: table.rows().to_vec(), empty, flats: flats.clone() };
        self.kept.insert(id, listed);
        flats
    }

    /// Lets go of tables no longer in the document.
    pub fn prune(&mut self, doc: &Document) {
        if self.kept.len() > 16 {
            self.kept.retain(|id, _| doc.contains(*id));
        }
    }
}
