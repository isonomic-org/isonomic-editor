// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;

use crate::{BlockId, CellKey, ColumnId, RowId};

/// Why a model operation was refused. The document is unchanged when
/// an operation returns an error.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ModelError {
    UnknownBlock(BlockId),
    DuplicateBlock(BlockId),
    /// An index into a child list is past its end.
    BadIndex,
    /// A text range is out of bounds or not on a character boundary.
    BadRange,
    /// A block cannot be moved into itself or one of its descendants.
    Cycle,
    /// The block has no text of the kind the operation needs.
    NoText,
    /// Runs do not cover the text exactly, or an atom run is malformed.
    BadRuns,
    /// A limit from [`crate::Limits`] would be exceeded.
    Limit(&'static str),
    /// A property would be set to a value that does not fit its
    /// type's definition, or an editor's key to a value it may not hold.
    Unfit(String),
    /// The block was written by a newer version of its type, which this
    /// app may not edit (B28).
    Newer(BlockId),
    /// A table operation names a block whose content is not a table,
    /// or a table is given to a block of another type.
    NotTable(BlockId),
    /// A table would be turned into another type, or another block
    /// into a table.
    TableKind(BlockId),
    UnknownRow(RowId),
    UnknownColumn(ColumnId),
    /// A cell names a row or a column the table does not list.
    UnknownCell(CellKey),
    DuplicateRow(RowId),
    DuplicateColumn(ColumnId),
    DuplicateCell(CellKey),
}

impl fmt::Display for ModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownBlock(id) => write!(f, "unknown block {id}"),
            Self::DuplicateBlock(id) => write!(f, "block {id} already exists"),
            Self::BadIndex => f.write_str("child index out of range"),
            Self::BadRange => f.write_str("text range out of bounds or off a character boundary"),
            Self::Cycle => f.write_str("a block cannot move into its own subtree"),
            Self::NoText => f.write_str("the block has no text for this operation"),
            Self::BadRuns => f.write_str("runs do not match the text"),
            Self::Limit(which) => write!(f, "limit exceeded: {which}"),
            Self::Unfit(key) => write!(f, "{key:?} does not fit its definition"),
            Self::Newer(id) => write!(f, "block {id} was written by a newer version of its type"),
            Self::NotTable(id) => write!(f, "block {id} is not a table"),
            Self::TableKind(id) => {
                write!(f, "block {id} cannot change between a table and another type")
            }
            Self::UnknownRow(row) => write!(f, "unknown row {:032x}", row.0),
            Self::UnknownColumn(column) => write!(f, "unknown column {:032x}", column.0),
            Self::UnknownCell(key) => {
                write!(f, "no cell at row {:032x}, column {:032x}", key.row.0, key.column.0)
            }
            Self::DuplicateRow(row) => write!(f, "row {:032x} is listed already", row.0),
            Self::DuplicateColumn(column) => {
                write!(f, "column {:032x} is listed already", column.0)
            }
            Self::DuplicateCell(key) => {
                write!(
                    f,
                    "cell at row {:032x}, column {:032x} is given twice",
                    key.row.0, key.column.0
                )
            }
        }
    }
}

impl std::error::Error for ModelError {}
