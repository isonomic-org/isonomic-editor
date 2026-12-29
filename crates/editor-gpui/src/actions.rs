// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use ui::{App, KeyBinding};

/// The key context the editor view sets; bindings apply only inside.
pub const CONTEXT: &str = "IsonomicEditor";
/// The key context of an embed's row (B50).
pub const EMBED_CONTEXT: &str = "IsonomicEditorEmbed";
/// Where the editor's keys act: in an editor but not in an embed's row,
/// where they are the engine's, unless that holds an editor of its own.
const KEYS_CONTEXT: &str = "(IsonomicEditor && !IsonomicEditorEmbed) || \
     (IsonomicEditorEmbed > IsonomicEditor)";
/// The key context of the search bar.
pub const FIND_CONTEXT: &str = "IsonomicEditorFind";
/// The key context of the link bar.
pub const LINK_CONTEXT: &str = "IsonomicEditorLink";

ui::actions!(
    editor,
    [
        Backspace,
        BackspaceWord,
        Delete,
        DeleteWord,
        DeleteToLineStart,
        DeleteToLineEnd,
        Newline,
        Indent,
        Outdent,
        Undo,
        Redo,
        MoveLeft,
        MoveRight,
        MoveUp,
        MoveDown,
        MoveToStart,
        MoveToEnd,
        SelectLeft,
        SelectRight,
        SelectUp,
        SelectDown,
        SelectToStart,
        SelectToEnd,
        SelectAll,
        Cancel,
        Find,
        FindNext,
        FindPrevious,
        EditLink,
        MoveBlockUp,
        MoveBlockDown,
        TurnIntoText,
        TurnIntoHeading1,
        TurnIntoHeading2,
        TurnIntoHeading3,
        TurnIntoTodo,
        TurnIntoBulleted,
        TurnIntoNumbered,
        TurnIntoQuote,
        TurnIntoCode,
        MoveWordLeft,
        MoveWordRight,
        SelectWordLeft,
        SelectWordRight,
        MoveToDocumentStart,
        MoveToDocumentEnd,
        SelectToDocumentStart,
        SelectToDocumentEnd,
        ToggleBold,
        ToggleItalic,
        ToggleUnderline,
        ToggleStrike,
        ToggleCode,
        ToggleHighlight,
        ToggleEquation,
        Copy,
        Cut,
        Paste,
        PastePlain,
        ToggleCollapsed,
        ModifiedNewline,
        FocusToolbar,
        OpenBlockMenu,
        OpenRowMenu,
        OpenColumnMenu,
    ]
);

/// The platform's command modifier with a key: Command on macOS,
/// Control elsewhere.
#[cfg(target_os = "macos")]
macro_rules! secondary {
    ($key:literal) => {
        concat!("cmd-", $key)
    };
}

#[cfg(not(target_os = "macos"))]
macro_rules! secondary {
    ($key:literal) => {
        concat!("ctrl-", $key)
    };
}

/// The key that moves by a word with an arrow: Option on macOS,
/// Control elsewhere.
#[cfg(target_os = "macos")]
macro_rules! by_word {
    ($key:literal) => {
        concat!("alt-", $key)
    };
}

#[cfg(not(target_os = "macos"))]
macro_rules! by_word {
    ($key:literal) => {
        concat!("ctrl-", $key)
    };
}

/// The keys for the start and end of the document: Command with Up and
/// Down on macOS, Control with Home and End elsewhere.
#[cfg(target_os = "macos")]
const DOCUMENT_EDGES: [&str; 4] = ["cmd-up", "cmd-down", "cmd-shift-up", "cmd-shift-down"];
#[cfg(not(target_os = "macos"))]
const DOCUMENT_EDGES: [&str; 4] = ["ctrl-home", "ctrl-end", "ctrl-shift-home", "ctrl-shift-end"];

/// The keys that delete to the start and the end of the line: Command
/// with Backspace and Delete on macOS, Control and Shift with them
/// elsewhere, where Control alone deletes a word.
#[cfg(target_os = "macos")]
const LINE_DELETES: [&str; 2] = ["cmd-backspace", "cmd-delete"];
#[cfg(not(target_os = "macos"))]
const LINE_DELETES: [&str; 2] = ["ctrl-shift-backspace", "ctrl-shift-delete"];

/// Calls `each` with every action a key of the editor's does.
pub(crate) fn each_action(mut each: impl FnMut(&dyn ui::Action)) {
    thread_local! {
        static BINDINGS: Vec<KeyBinding> = bindings();
    }
    BINDINGS.with(|bindings| bindings.iter().for_each(|binding| each(binding.action())));
}

fn bindings() -> Vec<KeyBinding> {
    let context = Some(KEYS_CONTEXT);
    vec![
        KeyBinding::new("backspace", Backspace, context),
        KeyBinding::new("alt-backspace", BackspaceWord, context),
        KeyBinding::new("delete", Delete, context),
        KeyBinding::new(LINE_DELETES[0], DeleteToLineStart, context),
        KeyBinding::new(LINE_DELETES[1], DeleteToLineEnd, context),
        KeyBinding::new("alt-delete", DeleteWord, context),
        KeyBinding::new(by_word!("backspace"), BackspaceWord, context),
        KeyBinding::new(by_word!("delete"), DeleteWord, context),
        KeyBinding::new("enter", Newline, context),
        KeyBinding::new("escape", Cancel, context),
        KeyBinding::new("tab", Indent, context),
        KeyBinding::new("shift-tab", Outdent, context),
        KeyBinding::new(secondary!("z"), Undo, context),
        KeyBinding::new(secondary!("shift-z"), Redo, context),
        KeyBinding::new("left", MoveLeft, context),
        KeyBinding::new("right", MoveRight, context),
        KeyBinding::new("up", MoveUp, context),
        KeyBinding::new("down", MoveDown, context),
        KeyBinding::new("home", MoveToStart, context),
        KeyBinding::new("end", MoveToEnd, context),
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-left", MoveToStart, context),
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-right", MoveToEnd, context),
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-shift-left", SelectToStart, context),
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-shift-right", SelectToEnd, context),
        KeyBinding::new("shift-left", SelectLeft, context),
        KeyBinding::new("shift-right", SelectRight, context),
        KeyBinding::new("shift-up", SelectUp, context),
        KeyBinding::new("shift-down", SelectDown, context),
        KeyBinding::new("shift-home", SelectToStart, context),
        KeyBinding::new("shift-end", SelectToEnd, context),
        KeyBinding::new(by_word!("left"), MoveWordLeft, context),
        KeyBinding::new(by_word!("right"), MoveWordRight, context),
        KeyBinding::new(by_word!("shift-left"), SelectWordLeft, context),
        KeyBinding::new(by_word!("shift-right"), SelectWordRight, context),
        KeyBinding::new(DOCUMENT_EDGES[0], MoveToDocumentStart, context),
        KeyBinding::new(DOCUMENT_EDGES[1], MoveToDocumentEnd, context),
        KeyBinding::new(DOCUMENT_EDGES[2], SelectToDocumentStart, context),
        KeyBinding::new(DOCUMENT_EDGES[3], SelectToDocumentEnd, context),
        KeyBinding::new(secondary!("a"), SelectAll, context),
        KeyBinding::new(secondary!("f"), Find, context),
        KeyBinding::new(secondary!("k"), EditLink, context),
        KeyBinding::new("alt-shift-up", MoveBlockUp, context),
        KeyBinding::new("alt-shift-down", MoveBlockDown, context),
        KeyBinding::new(secondary!("alt-0"), TurnIntoText, context),
        KeyBinding::new(secondary!("alt-1"), TurnIntoHeading1, context),
        KeyBinding::new(secondary!("alt-2"), TurnIntoHeading2, context),
        KeyBinding::new(secondary!("alt-3"), TurnIntoHeading3, context),
        KeyBinding::new(secondary!("alt-4"), TurnIntoTodo, context),
        KeyBinding::new(secondary!("alt-5"), TurnIntoBulleted, context),
        KeyBinding::new(secondary!("alt-6"), TurnIntoNumbered, context),
        KeyBinding::new(secondary!("alt-7"), TurnIntoQuote, context),
        KeyBinding::new(secondary!("alt-8"), TurnIntoCode, context),
        KeyBinding::new(secondary!("g"), FindNext, context),
        KeyBinding::new(secondary!("shift-g"), FindPrevious, context),
        KeyBinding::new(secondary!("b"), ToggleBold, context),
        KeyBinding::new(secondary!("i"), ToggleItalic, context),
        KeyBinding::new(secondary!("u"), ToggleUnderline, context),
        KeyBinding::new(secondary!("shift-x"), ToggleStrike, context),
        KeyBinding::new(secondary!("e"), ToggleCode, context),
        KeyBinding::new(secondary!("c"), Copy, context),
        KeyBinding::new(secondary!("x"), Cut, context),
        KeyBinding::new(secondary!("v"), Paste, context),
        KeyBinding::new(secondary!("shift-v"), PastePlain, context),
        KeyBinding::new(secondary!("shift-h"), ToggleHighlight, context),
        KeyBinding::new(secondary!("shift-e"), ToggleEquation, context),
        KeyBinding::new(secondary!("enter"), ToggleCollapsed, context),
        KeyBinding::new("shift-enter", ModifiedNewline, context),
        KeyBinding::new("alt-f10", FocusToolbar, context),
        KeyBinding::new(secondary!("/"), OpenBlockMenu, context),
        KeyBinding::new(secondary!("alt-r"), OpenRowMenu, context),
        KeyBinding::new(secondary!("alt-c"), OpenColumnMenu, context),
    ]
}

pub(crate) fn bind_keys(cx: &mut App) {
    cx.bind_keys(bindings());
    cx.bind_keys([KeyBinding::new("escape", Cancel, Some(LINK_CONTEXT))]);
    let find = Some(FIND_CONTEXT);
    cx.bind_keys([
        KeyBinding::new("escape", Cancel, find),
        KeyBinding::new(secondary!("g"), FindNext, find),
        KeyBinding::new(secondary!("shift-g"), FindPrevious, find),
    ]);
}
