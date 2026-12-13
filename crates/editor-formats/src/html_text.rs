// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gathering the text of a block or a table cell read from HTML:
//! whitespace collapsed as a browser shows it, line breaks kept, and
//! characters a document never holds removed.

use editor_model::{ATOM_CHAR, InlineText, Marks};

/// Text being gathered for one block or one table cell.
#[derive(Default)]
pub(crate) struct Pending {
    pub(crate) text: InlineText,
    /// Whitespace was seen since the last text.
    pub(crate) space: bool,
    /// The marks where that whitespace was, which the space takes.
    space_marks: Option<Marks>,
    /// The last text was a line break, so no space starts the next.
    broke: bool,
    /// A paragraph ended here: the next text starts on a new line.
    pub(crate) para: bool,
    /// A line break was read, so even with no text this is a block.
    any: bool,
}

/// Characters a document never holds: controls other than tab and line
/// feed, and the atom placeholder.
fn kept(ch: char) -> bool {
    ch != ATOM_CHAR && (!ch.is_control() || matches!(ch, '\t' | '\n'))
}

impl Pending {
    /// Text with no whitespace of its own; a space goes before it when
    /// whitespace was seen since the last text, a line break when a
    /// paragraph ended.
    pub(crate) fn put(&mut self, piece: InlineText) {
        if piece.is_empty() {
            return;
        }
        if self.para && !self.text.is_empty() {
            self.text.append(&InlineText::plain("\n"));
        } else if self.space && !self.broke && !self.text.is_empty() {
            let marks = self.space_marks.take().unwrap_or_default();
            self.text.append(&InlineText::styled(" ", marks));
        }
        (self.space, self.broke, self.para, self.space_marks) = (false, false, false, None);
        self.text.append(&piece);
    }

    /// Decoded text, whitespace collapsed as a browser shows it.
    pub(crate) fn words(&mut self, text: &str, marks: &Marks) {
        let mut word = String::new();
        for ch in text.chars().filter(|ch| kept(*ch) || *ch == '\r' || *ch == '\x0c') {
            if matches!(ch, ' ' | '\t' | '\n' | '\r' | '\x0c') {
                if !word.is_empty() {
                    self.put(InlineText::styled(&std::mem::take(&mut word), marks.clone()));
                }
                self.space = true;
                // The first whitespace of a run of it sets the marks.
                self.space_marks.get_or_insert_with(|| marks.clone());
            } else {
                word.push(ch);
            }
        }
        if !word.is_empty() {
            self.put(InlineText::styled(&word, marks.clone()));
        }
    }

    /// Decoded text kept as written, as in a code block.
    pub(crate) fn raw(&mut self, text: &str) {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let text: String = text.chars().filter(|ch| kept(*ch)).collect();
        if !text.is_empty() {
            self.text.append(&InlineText::plain(&text));
        }
    }

    pub(crate) fn line_break(&mut self) {
        self.text.append(&InlineText::plain("\n"));
        (self.space, self.broke, self.para, self.any) = (false, true, false, true);
        self.space_marks = None;
    }

    /// The text gathered, without the one line break a browser does not
    /// show at its end; `None` when there is none and no line break.
    pub(crate) fn take(&mut self) -> Option<InlineText> {
        let mut text = std::mem::take(&mut self.text);
        let any = self.any;
        *self = Pending::default();
        if text.text().ends_with('\n') {
            text = text.slice(0..text.len() - 1);
        }
        (!text.is_empty() || any).then_some(text)
    }
}
