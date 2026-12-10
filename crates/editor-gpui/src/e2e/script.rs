// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a scenario is made of.

use ui::App;

use crate::{EditorState, EditorView, Preset};

/// A view and the app it lives in, for a [`Check::Custom`].
pub type Probe<'a> = (&'a EditorView, &'a App);

/// What a host does to the focused editor's state through its API.
pub type HostCall = fn(&mut EditorState, &mut ui::Context<EditorState>);

/// What a host does to the focused view through its API.
pub type ViewCall = fn(&mut EditorView, &mut ui::Window, &mut ui::Context<EditorView>);

/// A document, the editors that show it and what is done to them.
pub struct Scenario {
    pub name: &'static str,
    /// The numbers of the features of `docs/FEATURES.md` it covers.
    pub features: &'static [u32],
    /// The document every editor starts with, as Markdown.
    pub markdown: &'static str,
    /// How many editors show the document: one, or two replicas side
    /// by side that [`Step::Sync`] exchanges changes between.
    pub editors: usize,
    pub steps: Vec<Step>,
}

impl Scenario {
    pub fn new(name: &'static str, features: &'static [u32], markdown: &'static str) -> Self {
        Self { name, features, markdown, editors: 1, steps: Vec::new() }
    }

    /// Two replicas of the document, side by side.
    pub fn pair(mut self) -> Self {
        self.editors = 2;
        self
    }

    pub fn then(mut self, step: Step) -> Self {
        self.steps.push(step);
        self
    }

    /// Types text into the focused editor, a key at a time.
    pub fn typed(self, text: &str) -> Self {
        self.then(Step::Type(text.to_owned()))
    }

    /// Presses keys, separated by spaces. `secondary` is the platform's
    /// command modifier, `word` the one that moves by words,
    /// `document-start` and `document-end` those keys, and
    /// `line-backspace` and `line-delete` the keys that remove to the
    /// line's edge.
    pub fn keys(self, keys: &str) -> Self {
        self.then(Step::Keys(keys.to_owned()))
    }

    pub fn click(self, at: Target) -> Self {
        self.then(Step::Click { at, clicks: 1, shift: false, secondary: false })
    }

    pub fn expect(self, check: Check) -> Self {
        self.then(Step::Expect(check))
    }

    /// Expects the focused editor's document as Markdown.
    pub fn markdown(self, markdown: &str) -> Self {
        self.expect(Check::Markdown(markdown.to_owned()))
    }

    pub fn shot(self, name: &'static str) -> Self {
        self.then(Step::Shot(name))
    }
}

/// A place on screen, found from the last frame's geometry when the
/// step runs. Blocks are counted in document order, from 0.
#[derive(Clone, Debug)]
pub enum Target {
    /// Where the caret would be drawn at this byte offset.
    Text { block: usize, offset: usize },
    /// The end of the block's text.
    End(usize),
    /// The block's handle, left of its row.
    Handle(usize),
    /// Left of the block's text by this many pixels, level with its
    /// first line: a to-do's box, a toggle's triangle.
    Before(usize, f32),
    /// Inside the block's row, this far down it (0 the top, 1 the
    /// bottom), a few pixels in.
    InRow(usize, f32),
    /// The middle of the insert menu.
    InsertMenu,
    /// The first button of the format toolbar.
    ToolbarFirst,
    /// The last row of the open block menu.
    BlockMenuLast,
    /// A button of the replace bar.
    Replace(crate::ReplaceButton),
    /// The middle of the row of text colors.
    Palette,
    /// The table of contents entry for this heading.
    ContentsEntry(usize),
    /// The language button over this code block.
    LanguageButton(usize),
    /// This entry of the open language list.
    LanguageChoice(usize),
    /// A few pixels past where the block's row starts, halfway down:
    /// a row with no text, such as an unknown block.
    Row(usize),
    /// A point in the window.
    Point(f32, f32),
    /// The middle of a table cell's text: the table block, then the
    /// row and the column, counted from 0.
    Cell(usize, usize, usize),
    /// As [`Target::Cell`], this far across and down the cell's text
    /// (0 its start or top, 1 its end or bottom).
    CellAt(usize, usize, usize, f32, f32),
    /// A grip or an add bar of the table block, while it shows.
    Table(usize, TablePart),
}

/// A piece of a table's chrome, its rows and columns counted from 0.
#[derive(Clone, Copy, Debug)]
pub enum TablePart {
    RowGrip(usize),
    ColumnGrip(usize),
    AddRow,
    AddColumn,
    /// The border right of this column.
    Border(usize),
}

/// One thing a person does, or a check of what they see.
pub enum Step {
    /// Typed characters, each a key press that the input handler turns
    /// into text.
    Type(String),
    /// Key presses (see [`Scenario::keys`]).
    Keys(String),
    /// An input method: each string is the marked text in turn, and the
    /// last string is committed.
    Compose(Vec<String>, String),
    /// An input method marks this text, and stays composing.
    Mark(String),
    /// The input method commits this text in place of what it marked.
    Commit(String),
    /// An input method that is cancelled after marking this text.
    ComposeCancel(String),
    Click {
        at: Target,
        clicks: usize,
        shift: bool,
        secondary: bool,
    },
    /// Press at one place, move in steps to another, let go.
    Drag {
        from: Target,
        to: Target,
    },
    /// A press on a block's handle, moves to a place, and either a
    /// release or (with `escape`) Escape before letting go.
    DragHandle {
        block: usize,
        to: Target,
        escape: bool,
    },
    /// The button pressed here and held.
    Press(Target),
    /// A move with the button held.
    MoveHeld(Target),
    /// The button let go here.
    Release(Target),
    /// A move of the pointer with no button held: hover.
    Hover(Target),
    /// The wheel, by this many pixels down.
    Wheel(f32),
    /// Puts text on the clipboard, as another application would.
    Clipboard(String),
    /// Exchanges changes between the two editors, both ways.
    Sync,
    /// Gives the keys to this editor.
    Focus(usize),
    /// What the host sets: the editor's preset.
    Preset(Preset),
    /// Waits for this long in the windowed player; headless, draws a
    /// frame for every 16 ms of it.
    Pause(u64),
    /// Saves a screenshot under this name where a renderer runs.
    Shot(&'static str),
    /// What the host does through the editor's API, named.
    Host(&'static str, HostCall),
    /// The same, for what the view offers.
    View(&'static str, ViewCall),
    /// Remembers the block IDs and revisions, for [`Check::SameIds`],
    /// [`Check::Changed`] and [`Check::NoReusedIds`].
    Remember,
    Expect(Check),
}

/// What is checked after the steps before it.
pub enum Check {
    /// The focused editor's document as Markdown.
    Markdown(String),
    /// Both editors show the same document.
    Converged,
    /// Editor `n`'s document as Markdown.
    MarkdownOf(usize, String),
    /// A caret at this block and byte offset.
    Caret(usize, usize),
    /// The text the selection covers, as copy would put it, without
    /// the trailing newline.
    Selected(String),
    /// Whole blocks selected, by index.
    BlocksSelected(Vec<usize>),
    /// The block's text, exactly.
    Text(usize, String),
    /// The block's type name.
    Kind(usize, &'static str),
    /// How many blocks the document has.
    Blocks(usize),
    /// The block IDs are those of the last [`Step::Remember`].
    SameIds,
    /// The blocks, by index, whose revision changed since the last
    /// [`Step::Remember`]; no others did.
    Changed(Vec<usize>),
    /// No block that is new since the last [`Step::Remember`] has an ID
    /// seen at an earlier one.
    NoReusedIds,
    InsertMenuOpen(bool),
    BlockMenuOpen(bool),
    ToolbarShown(bool),
    /// The text on the clipboard.
    Clipboard(String),
    /// Matches of the open search.
    Found(usize),
    /// Anything else, read from the view.
    Custom(&'static str, fn(Probe) -> Result<(), String>),
}
