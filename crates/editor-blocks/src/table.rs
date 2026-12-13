// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The table block of the standard set (B32): rows, columns and cells
//! of inline text, two header switches, the background tune alone, and
//! one insert menu row. Its formats are the editor's own (B40) and its
//! commands are in every editor's set (B39).

use editor_model::{
    BlockSchema, ChildPolicy, ContentKind, PropDef, PropType, PropValue, TunePolicy, kinds,
};

use crate::{BACKGROUND_TUNE, BlockSpec, MenuEntry};

/// Whether the first row is the table's header; `true` unless set.
pub const HEADER_ROW: &str = "header_row";
/// Whether the first column is the table's header; `false` unless set.
pub const HEADER_COLUMN: &str = "header_column";

/// The table block's spec.
pub(crate) struct TableSpec;

impl BlockSpec for TableSpec {
    fn name(&self) -> &'static str {
        kinds::TABLE
    }

    fn schema(&self) -> BlockSchema {
        let flag = |name, default| PropDef::new(name, PropType::Bool, PropValue::Bool(default));
        BlockSchema::new(kinds::TABLE, ContentKind::Table, ChildPolicy::None)
            .prop(flag(HEADER_ROW, true))
            .prop(flag(HEADER_COLUMN, false))
            .tunes(TunePolicy::Only(vec![BACKGROUND_TUNE.to_owned()]))
    }

    /// One row: a table of three rows and three columns with a header
    /// row (`editor_commands::MENU_TABLE`), the caret in its first cell.
    fn menu(&self) -> Vec<MenuEntry> {
        vec![
            MenuEntry::new("Table", &["table", "grid", "rows", "columns"], kinds::TABLE)
                .group(crate::ADVANCED_GROUP),
        ]
    }
}
