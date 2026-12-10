// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tables (features 50 and 90): every row of the row and column menus,
//! the header switches, the add bars and what a read-only editor shows,
//! each change one undo step, with screenshots in light and dark.

use crate::e2e::script::{Check, Probe, Scenario, Step, TablePart, Target};
use crate::{EditorView, Preset, TableChrome};

/// A table with a header row and two rows under it, then a paragraph.
const TABLE: &str = "| h1 | h2 |\n| --- | --- |\n| a | b |\n| c | d |\n\nend\n";

/// What [`TABLE`] reads back as.
const TABLE_OUT: &str = "| h1 | h2 |\n| --- | --- |\n| a | b |\n| c | d |\n\nend\n";

fn dark(_: &mut EditorView, window: &mut ui::Window, cx: &mut ui::Context<EditorView>) {
    ui::component::Theme::change(ui::component::ThemeMode::Dark, Some(window), cx);
}

fn table_prop(view: &EditorView, cx: &ui::App, name: &str) -> Option<bool> {
    let doc = view.state().read(cx).snapshot();
    let id = *doc.flat().first()?;
    doc.get(id)?.props.get(name)?.as_bool()
}

fn header_row_off((view, cx): Probe) -> Result<(), String> {
    match table_prop(view, cx, editor_blocks::table::HEADER_ROW) {
        Some(false) => Ok(()),
        other => Err(format!("header_row {other:?}")),
    }
}

fn header_column_on((view, cx): Probe) -> Result<(), String> {
    match table_prop(view, cx, editor_blocks::table::HEADER_COLUMN) {
        Some(true) => Ok(()),
        other => Err(format!("header_column {other:?}")),
    }
}

fn first_width(view: &EditorView, cx: &ui::App) -> Option<f64> {
    let doc = view.state().read(cx).snapshot();
    let id = *doc.flat().first()?;
    doc.get(id)?.content.table()?.columns().first()?.width
}

fn first_column_widened((view, cx): Probe) -> Result<(), String> {
    match first_width(view, cx) {
        Some(width) if (2. ..=60.).contains(&width) => Ok(()),
        other => Err(format!("width {other:?}")),
    }
}

fn first_column_cleared((view, cx): Probe) -> Result<(), String> {
    match first_width(view, cx) {
        None => Ok(()),
        other => Err(format!("width {other:?}")),
    }
}

fn no_chrome((view, cx): Probe) -> Result<(), String> {
    let doc = view.state().read(cx).snapshot();
    let id = *doc.flat().first().ok_or("no blocks")?;
    let table = doc.get(id).and_then(|block| block.content.table()).ok_or("no table")?;
    let row = *table.rows().first().ok_or("no rows")?;
    let pieces = [TableChrome::RowGrip(row), TableChrome::AddRow, TableChrome::AddColumn];
    match pieces.iter().find(|piece| view.table_chrome_bounds(id, **piece).is_some()) {
        Some(piece) => Err(format!("{piece:?} is drawn")),
        None => Ok(()),
    }
}

/// Opens the menu of row `r` (or column `c`) from its grip, moves down
/// to its row `item` with the keys and presses Enter; the document is
/// then `after`, and one undo takes it back.
fn menu_row(name: &'static str, grip: TablePart, item: usize, after: &str) -> Scenario {
    let (r, c) = match grip {
        TablePart::RowGrip(r) => (r, 0),
        TablePart::ColumnGrip(c) => (1, c),
        _ => (1, 0),
    };
    let downs = vec!["down"; item + 1].join(" ");
    Scenario::new(name, &[50, 90], TABLE)
        .click(Target::Cell(0, r, c))
        .click(Target::Table(0, grip))
        .expect(Check::BlockMenuOpen(true))
        .keys(&downs)
        .shot("menu")
        .keys("enter")
        .expect(Check::BlockMenuOpen(false))
        .markdown(after)
        .keys("secondary-z")
        .markdown(TABLE_OUT)
}

pub fn scenarios() -> Vec<Scenario> {
    let row = TablePart::RowGrip(1);
    let column = TablePart::ColumnGrip(1);
    vec![
        menu_row(
            "the_row_menu_inserts_above",
            row,
            0,
            "| h1 | h2 |\n| --- | --- |\n|||\n| a | b |\n| c | d |\n\nend\n",
        ),
        menu_row(
            "the_row_menu_inserts_below",
            row,
            1,
            "| h1 | h2 |\n| --- | --- |\n| a | b |\n|||\n| c | d |\n\nend\n",
        ),
        menu_row(
            "the_row_menu_moves_up",
            row,
            2,
            "| a | b |\n| --- | --- |\n| h1 | h2 |\n| c | d |\n\nend\n",
        ),
        menu_row(
            "the_row_menu_moves_down",
            row,
            3,
            "| h1 | h2 |\n| --- | --- |\n| c | d |\n| a | b |\n\nend\n",
        ),
        menu_row(
            "the_row_menu_duplicates",
            row,
            4,
            "| h1 | h2 |\n| --- | --- |\n| a | b |\n| a | b |\n| c | d |\n\nend\n",
        ),
        menu_row(
            "the_row_menu_clears",
            row,
            5,
            "| h1 | h2 |\n| --- | --- |\n|||\n| c | d |\n\nend\n",
        ),
        menu_row("the_row_menu_deletes", row, 6, "| h1 | h2 |\n| --- | --- |\n| c | d |\n\nend\n"),
        menu_row(
            "the_column_menu_inserts_left",
            column,
            0,
            "| h1 || h2 |\n| --- | --- | --- |\n| a || b |\n| c || d |\n\nend\n",
        ),
        menu_row(
            "the_column_menu_inserts_right",
            column,
            1,
            "| h1 | h2 ||\n| --- | --- | --- |\n| a | b ||\n| c | d ||\n\nend\n",
        ),
        menu_row(
            "the_column_menu_moves_left",
            column,
            2,
            "| h2 | h1 |\n| --- | --- |\n| b | a |\n| d | c |\n\nend\n",
        ),
        menu_row(
            "the_column_menu_moves_right",
            TablePart::ColumnGrip(0),
            3,
            "| h2 | h1 |\n| --- | --- |\n| b | a |\n| d | c |\n\nend\n",
        ),
        menu_row(
            "the_column_menu_aligns_left",
            column,
            4,
            "| h1 | h2 |\n| --- | :--- |\n| a | b |\n| c | d |\n\nend\n",
        ),
        menu_row(
            "the_column_menu_centers",
            column,
            5,
            "| h1 | h2 |\n| --- | :---: |\n| a | b |\n| c | d |\n\nend\n",
        ),
        menu_row(
            "the_column_menu_aligns_right",
            column,
            6,
            "| h1 | h2 |\n| --- | ---: |\n| a | b |\n| c | d |\n\nend\n",
        ),
        menu_row(
            "the_column_menu_duplicates",
            column,
            7,
            "| h1 | h2 | h2 |\n| --- | --- | --- |\n| a | b | b |\n| c | d | d |\n\nend\n",
        ),
        menu_row(
            "the_column_menu_clears",
            column,
            8,
            "| h1 ||\n| --- | --- |\n| a ||\n| c ||\n\nend\n",
        ),
        menu_row("the_column_menu_deletes", column, 9, "| h1 |\n| --- |\n| a |\n| c |\n\nend\n"),
        Scenario::new("the_header_row_switch", &[50, 90], TABLE)
            .click(Target::Handle(0))
            .expect(Check::BlockMenuOpen(true))
            .keys("down")
            .shot("block-menu")
            .keys("enter")
            .expect(Check::Custom("the header row is off", header_row_off))
            .keys("secondary-z")
            .markdown(TABLE_OUT),
        Scenario::new("the_header_column_switch", &[50, 90], TABLE)
            .click(Target::Handle(0))
            .keys("down down enter")
            .expect(Check::Custom("the header column is on", header_column_on))
            .shot("header-column")
            .keys("secondary-z")
            .markdown(TABLE_OUT),
        Scenario::new("the_add_bars_add_a_row_and_a_column", &[50, 90], TABLE)
            .then(Step::Hover(Target::Cell(0, 2, 1)))
            .click(Target::Table(0, TablePart::AddRow))
            .markdown("| h1 | h2 |\n| --- | --- |\n| a | b |\n| c | d |\n|||\n\nend\n")
            .then(Step::Hover(Target::Cell(0, 2, 1)))
            .click(Target::Table(0, TablePart::AddColumn))
            .markdown("| h1 | h2 ||\n| --- | --- | --- |\n| a | b ||\n| c | d ||\n||||\n\nend\n")
            .keys("secondary-z")
            .keys("secondary-z")
            .markdown(TABLE_OUT),
        Scenario::new("a_row_dragged_by_its_grip", &[50, 90], TABLE)
            .click(Target::Cell(0, 1, 0))
            .then(Step::Drag {
                from: Target::Table(0, TablePart::RowGrip(1)),
                to: Target::CellAt(0, 2, 1, 0.5, 0.95),
            })
            .markdown("| h1 | h2 |\n| --- | --- |\n| c | d |\n| a | b |\n\nend\n")
            .expect(Check::BlockMenuOpen(false))
            .keys("secondary-z")
            .markdown(TABLE_OUT),
        Scenario::new("escape_puts_a_dragged_row_back", &[50, 90], TABLE)
            .click(Target::Cell(0, 1, 0))
            .then(Step::Press(Target::Table(0, TablePart::RowGrip(1))))
            .then(Step::MoveHeld(Target::Cell(0, 2, 1)))
            .shot("drop-line")
            .keys("escape")
            .then(Step::Release(Target::Cell(0, 2, 1)))
            .markdown(TABLE_OUT),
        Scenario::new("a_column_dragged_by_its_grip", &[50, 90], TABLE)
            .click(Target::Cell(0, 1, 0))
            .then(Step::Drag {
                from: Target::Table(0, TablePart::ColumnGrip(0)),
                to: Target::CellAt(0, 1, 1, 0.95, 0.5),
            })
            .markdown("| h2 | h1 |\n| --- | --- |\n| b | a |\n| d | c |\n\nend\n")
            .keys("secondary-z")
            .markdown(TABLE_OUT),
        Scenario::new("a_column_border_dragged_and_double_clicked", &[50, 90], TABLE)
            .then(Step::Hover(Target::Cell(0, 1, 1)))
            .then(Step::Drag {
                from: Target::Table(0, TablePart::Border(0)),
                to: Target::Cell(0, 1, 1),
            })
            .expect(Check::Custom("the first column has a width", first_column_widened))
            .shot("widened")
            .keys("secondary-z")
            .markdown(TABLE_OUT)
            .then(Step::Hover(Target::Cell(0, 1, 1)))
            .then(Step::Drag {
                from: Target::Table(0, TablePart::Border(0)),
                to: Target::Cell(0, 1, 1),
            })
            .then(Step::Hover(Target::Cell(0, 1, 1)))
            .then(Step::Click {
                at: Target::Table(0, TablePart::Border(0)),
                clicks: 2,
                shift: false,
                secondary: false,
            })
            .expect(Check::Custom("the width is cleared", first_column_cleared))
            .markdown(TABLE_OUT),
        Scenario::new("table_grips_and_menus_in_light_and_dark", &[50, 90], TABLE)
            .click(Target::Cell(0, 1, 1))
            .then(Step::Hover(Target::Cell(0, 2, 0)))
            .shot("light")
            .click(Target::Table(0, TablePart::RowGrip(2)))
            .shot("light-row-menu")
            .keys("escape")
            .then(Step::View("the dark theme", dark))
            .click(Target::Cell(0, 1, 1))
            .then(Step::Hover(Target::Cell(0, 2, 0)))
            .shot("dark")
            .click(Target::Table(0, TablePart::ColumnGrip(1)))
            .shot("dark-column-menu")
            .keys("escape")
            .markdown(TABLE_OUT),
        Scenario::new("a_read_only_table_shows_no_grips_or_bars", &[50, 90], TABLE)
            .then(Step::Preset(Preset::ReadOnly))
            .click(Target::Cell(0, 1, 0))
            .then(Step::Hover(Target::Cell(0, 1, 0)))
            .expect(Check::Custom("no grips or bars", no_chrome))
            .shot("read-only"),
    ]
}
