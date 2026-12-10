// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a table tells assistive technology (B38): each of its rows of
//! the index is a table, of the whole table's size, holding one row
//! with its place, and each cell is a cell, or a column or row header
//! in a header row or column, with its column's place and its text as
//! its name. Places count from zero, as the accessibility tree does.

use editor_model::RowId;
use ui::base::TestSupportExt as _;
use ui::{
    AnyElement, Div, InteractiveElement as _, IntoElement as _, ParentElement as _, Role, Stateful,
    StatefulInteractiveElement as _, Styled as _, div,
};

/// What a cell is to assistive technology: a column header in the
/// header row, a row header in the header column, a cell otherwise.
pub fn cell_role(in_header_row: bool, in_header_column: bool) -> Role {
    match (in_header_row, in_header_column) {
        (true, _) => Role::ColumnHeader,
        (false, true) => Role::RowHeader,
        (false, false) => Role::Cell,
    }
}

/// The name a cell is given: its text, or nothing while its row is not
/// read yet or the cell is held back.
pub fn cell_name(text: Option<&str>, shown: bool) -> &str {
    if shown { text.unwrap_or("") } else { "" }
}

/// A cell with its role, its column's place and its name.
pub(crate) fn cell(out: Stateful<Div>, role: Role, column: usize, name: &str) -> AnyElement {
    cell_semantics(out, role, column, name).test_support().into_any_element()
}

fn cell_semantics(out: Stateful<Div>, role: Role, column: usize, name: &str) -> Stateful<Div> {
    let out = out.role(role).aria_column_index(column);
    if name.is_empty() { out } else { out.aria_label(name.to_owned()) }
}

/// A table row, its cells laid out in `line`: a row with its place,
/// inside a table of the whole table's size. `key` is the table's.
pub(crate) fn row(
    line: Div,
    key: u64,
    (row, at): (RowId, usize),
    size: (usize, usize),
) -> AnyElement {
    let line = row_semantics(line.id("table-row"), at).test_support();
    let id = ui::ElementId::Name(format!("table-{key}-row-{}", row.0).into());
    table_semantics(div().id(id).w_full(), size).child(line).test_support().into_any_element()
}

fn row_semantics(line: Stateful<Div>, at: usize) -> Stateful<Div> {
    line.role(Role::Row).aria_row_index(at)
}

fn table_semantics(out: Stateful<Div>, (rows, columns): (usize, usize)) -> Stateful<Div> {
    out.role(Role::Table).aria_row_count(rows).aria_column_count(columns)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui::{Element as _, accesskit};

    fn node(element: &Stateful<Div>) -> accesskit::Node {
        let mut node = accesskit::Node::new(element.a11y_role().unwrap_or(Role::Unknown));
        element.write_a11y_info(&mut node);
        node
    }

    #[test]
    fn a_cell_carries_its_role_column_and_name() {
        let cell = cell_semantics(div().id("cell"), Role::ColumnHeader, 2, "Price");
        assert_eq!(cell.a11y_role(), Some(Role::ColumnHeader));
        let node = node(&cell);
        assert_eq!(node.column_index(), Some(2));
        assert_eq!(node.label(), Some("Price"));
        let empty = cell_semantics(div().id("cell"), Role::Cell, 0, "");
        assert_eq!(node_label(&empty), None);
    }

    fn node_label(element: &Stateful<Div>) -> Option<String> {
        node(element).label().map(str::to_owned)
    }

    #[test]
    fn a_row_carries_its_place_and_its_table_the_size() {
        let row = row_semantics(div().id("row"), 7);
        assert_eq!(row.a11y_role(), Some(Role::Row));
        assert_eq!(node(&row).row_index(), Some(7));
        let table = table_semantics(div().id("table"), (10_000, 200));
        assert_eq!(table.a11y_role(), Some(Role::Table));
        let node = node(&table);
        assert_eq!((node.row_count(), node.column_count()), (Some(10_000), Some(200)));
    }

    #[test]
    fn header_cells_are_named_as_such() {
        assert_eq!(cell_role(true, false), Role::ColumnHeader);
        assert_eq!(cell_role(true, true), Role::ColumnHeader);
        assert_eq!(cell_role(false, true), Role::RowHeader);
        assert_eq!(cell_role(false, false), Role::Cell);
        assert_eq!(cell_name(Some("a"), true), "a");
        assert_eq!(cell_name(Some("a"), false), "");
        assert_eq!(cell_name(None, true), "");
    }
}
