// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading HTML into a document through the allow-list (B10, B12).
//!
//! Only what the model has is read: paragraphs, headings, lists and
//! to-dos, quotes, code, dividers, tables, the marks and links of safe
//! schemes, and dates. Every attribute is ignored except a link's
//! `href`, a few styles that set a mark, a code block's language, a
//! to-do's box, a date's `datetime` and what a table's cells say about
//! their alignment and width. Scripts, styles and the like are left out
//! with what they hold; any other element is left out with its text
//! kept. What was left out is noted in the reader's [`Notes`].
//!
//! The reader is total and linear: any input gives a valid document,
//! held to the limits it is read under, and nothing is fetched.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use editor_model::{
    BlockDraft, BlockId, Date, Document, IdSource, InlineText, Limits, Marks, PropValue, Registry,
    date_atom, kinds,
};

use crate::FormatError;
use crate::fit::Imported;
use crate::html_lex::{Lexer, Token, decode};
use crate::html_tags::{language, marks_of, role_of};
pub(crate) use crate::html_text::Pending;
use crate::markdown_in::Reader;
use crate::sanitize::attribute;

/// What the reader left out or changed, by what it was, with how many
/// times: `script`, `<blink>`, `image`, `link`, `formatting`, ...
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Notes(pub(crate) BTreeMap<String, usize>);

impl Notes {
    pub(crate) fn note(&mut self, what: impl Into<String>) {
        *self.0.entry(what.into()).or_insert(0) += 1;
    }
}

/// What the text inside an element becomes.
#[derive(Clone, Debug, PartialEq)]
enum Leaf {
    /// A paragraph, or the text of the list item or quote it is in.
    Text,
    Heading(i64),
    /// A code block with its language, if it names one.
    Code(Option<String>),
}

/// What an element is to the reader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    /// Sets marks, or nothing.
    Inline,
    /// Ends the text before it and starts new text: `p`, `div`, ...
    Soft,
    /// A block of its own, or one that holds blocks: headings, lists,
    /// code, quotes and tables. The list item or quote it is in is
    /// made before it, so it goes under that.
    Hard,
    /// A list item or a quote: the first text in it is its own, and
    /// blocks after that go under it.
    Holder,
    /// A table being read, with its rows and cells.
    Table,
}

pub(crate) struct Entry {
    name: String,
    role: Role,
    marks: Marks,
    leaf: Leaf,
    /// The nearest list item or quote this element is, or is in, by
    /// index.
    ctx: Option<usize>,
    /// The nearest list item or quote the element below this one is,
    /// or is in: for a list item or quote, the one around it.
    outer: Option<usize>,
    /// Text inside is left out: the readable form of a date.
    skip: bool,
    /// For a list item or quote: the type and properties of its block,
    /// whether it was made, and its ID when it was.
    kind: &'static str,
    checked: Option<bool>,
    made: bool,
    own: Option<BlockId>,
}

pub(crate) struct HtmlReader<'a> {
    pub(crate) reader: Reader<'a>,
    pub(crate) stack: Vec<Entry>,
    /// How many of each name are open, so a closing tag never searches
    /// the stack in vain.
    counts: HashMap<String, usize>,
    /// Indices of the open lists and list items, innermost last.
    lists: Vec<usize>,
    pub(crate) pending: Pending,
    pub(crate) notes: Notes,
    /// The tables being read; the reader of each is in `html_in_table`.
    pub(crate) tables: Vec<crate::html_in_table::TableRead>,
    /// The first text of a code block starts after one line end.
    pre_start: bool,
}

impl<'a> HtmlReader<'a> {
    fn new(doc: Document, ids: &'a mut dyn IdSource) -> Self {
        Self {
            reader: Reader { doc, ids, lists: Vec::new(), cut: Vec::new() },
            stack: Vec::new(),
            counts: HashMap::new(),
            lists: Vec::new(),
            pending: Pending::default(),
            notes: Notes::default(),
            tables: Vec::new(),
            pre_start: false,
        }
    }

    pub(crate) fn top_marks(&self) -> Marks {
        self.stack.last().map(|entry| entry.marks.clone()).unwrap_or_default()
    }

    fn ctx(&self) -> Option<usize> {
        self.stack.last().and_then(|entry| entry.ctx)
    }

    /// Where a block made now goes: the block of the nearest list item
    /// or quote it is in that was made, or the top level.
    pub(crate) fn parent(&self) -> Option<BlockId> {
        let mut ctx = self.ctx();
        while let Some(at) = ctx {
            if let Some(id) = self.stack[at].own {
                return Some(id);
            }
            ctx = self.stack[at].outer;
        }
        None
    }

    /// Adds a block under `parent`, or under the deepest block above it
    /// that may take a child. A type the registry refuses is read as a
    /// paragraph; text with more runs than allowed loses its marks.
    pub(crate) fn make(
        &mut self,
        mut parent: Option<BlockId>,
        kind: &str,
        props: Vec<(&str, PropValue)>,
        mut text: InlineText,
    ) -> Option<BlockId> {
        let doc = &self.reader.doc;
        while let Some(at) = parent.filter(|at| doc.depth(*at) >= doc.limits().depth) {
            parent = doc.parent(at);
        }
        if text.runs().len() > doc.limits().runs {
            text = InlineText::plain(text.text());
            self.notes.note("formatting");
        }
        let mut draft = BlockDraft::new(self.reader.fresh(), kind).text(text.clone());
        for (key, value) in props {
            draft = draft.prop(key, value);
        }
        if let Some(id) = self.reader.add(parent, draft) {
            return Some(id);
        }
        if kind == kinds::PARAGRAPH || self.reader.doc.len() >= self.reader.doc.limits().blocks {
            return None;
        }
        let draft = BlockDraft::new(self.reader.fresh(), kinds::PARAGRAPH).text(text);
        self.reader.add(parent, draft)
    }

    /// Makes the list item or quote at `at`, with `text` as its own.
    fn make_holder(&mut self, at: usize, text: InlineText) {
        let mut ctx = self.stack[at].outer;
        let mut parent = None;
        while let Some(outer) = ctx {
            if let Some(id) = self.stack[outer].own {
                parent = Some(id);
                break;
            }
            ctx = self.stack[outer].outer;
        }
        let entry = &self.stack[at];
        let (kind, checked) = (entry.kind, entry.checked);
        let props = checked.map(|on| vec![("checked", PropValue::Bool(on))]).unwrap_or_default();
        let own = self.make(parent, kind, props, text);
        let entry = &mut self.stack[at];
        (entry.made, entry.own) = (true, own);
    }

    /// The list item or quote text goes to now, when not made yet.
    fn unmade_holder(&self) -> Option<usize> {
        self.ctx().filter(|at| !self.stack[*at].made)
    }

    /// Ends the text gathered and makes its block.
    pub(crate) fn flush(&mut self) {
        let leaf = self.stack.last().map_or(Leaf::Text, |entry| entry.leaf.clone());
        let Some(text) = self.pending.take() else { return };
        let parent = self.parent();
        match leaf {
            Leaf::Heading(level) => {
                self.make(parent, kinds::HEADING, vec![("level", PropValue::Int(level))], text);
            }
            Leaf::Code(lang) => {
                let props = lang.map(|lang| vec![("language", PropValue::Text(lang))]);
                let plain = InlineText::plain(text.text());
                self.make(parent, kinds::CODE, props.unwrap_or_default(), plain);
            }
            Leaf::Text => match self.unmade_holder() {
                Some(at) => self.make_holder(at, text),
                None => {
                    self.make(parent, kinds::PARAGRAPH, Vec::new(), text);
                }
            },
        }
    }

    /// A paragraph boundary: inside a quote not made yet it is a line
    /// break in the quote's text; anywhere else it ends the text.
    fn soft_boundary(&mut self) {
        let in_quote = self.unmade_holder().is_some_and(|at| self.stack[at].kind == kinds::QUOTE);
        if in_quote {
            self.pending.para = true;
        } else {
            self.flush();
        }
    }

    /// Before a block that may go under the list item or quote it is
    /// in: the text before it is ended, and the item made.
    fn hard_boundary(&mut self) {
        self.flush();
        if let Some(at) = self.unmade_holder() {
            self.make_holder(at, InlineText::new());
        }
    }

    fn push(&mut self, name: String, role: Role, inside: &str) {
        let outer = self.stack.last();
        let marks = marks_of(&name, inside, &outer.map(|e| e.marks.clone()).unwrap_or_default(), {
            &mut self.notes
        });
        let mut leaf = outer.map_or(Leaf::Text, |entry| entry.leaf.clone());
        let mut ctx = outer.and_then(|entry| entry.ctx);
        let around = ctx;
        let skip = outer.is_some_and(|entry| entry.skip);
        let (mut kind, mut checked) = ("", None);
        match name.as_str() {
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                leaf = Leaf::Heading((name.as_bytes()[1] - b'0').min(3).into());
            }
            "pre" | "listing" => {
                leaf = Leaf::Code(language(inside));
                self.pre_start = true;
            }
            "li" => {
                leaf = Leaf::Text;
                kind = match self.lists.last().map(|at| self.stack[*at].name.as_str()) {
                    Some("ol") => kinds::NUMBERED,
                    _ => kinds::BULLETED,
                };
                ctx = Some(self.stack.len());
            }
            "blockquote" => {
                (leaf, kind) = (Leaf::Text, kinds::QUOTE);
                ctx = Some(self.stack.len());
            }
            _ => {}
        }
        // A to-do item as some apps write it, `<li data-checked="true">`.
        if kind == kinds::BULLETED
            && let Some(on) = attribute(inside, "data-checked")
        {
            (kind, checked) = (kinds::TODO, Some(on == "true"));
        }
        if matches!(name.as_str(), "ul" | "ol" | "menu" | "dir" | "li") {
            self.lists.push(self.stack.len());
        }
        *self.counts.entry(name.clone()).or_insert(0) += 1;
        let (made, own, outer) = (false, None, around);
        let entry = Entry { name, role, marks, leaf, ctx, outer, skip, kind, checked, made, own };
        self.stack.push(entry);
    }

    /// Closes the open elements down to and including the one at `at`.
    fn close_to(&mut self, at: usize) {
        while self.stack.len() > at {
            let role = self.stack.last().map(|entry| entry.role);
            match role {
                Some(Role::Table) => self.end_table(),
                // Inside a table cell, blocks are words in its text.
                Some(role) if self.in_table() => {
                    if role != Role::Inline {
                        self.sink().space = true;
                    }
                }
                Some(Role::Soft) => self.soft_boundary(),
                Some(Role::Hard) => self.flush(),
                Some(Role::Holder) => {
                    self.flush();
                    let top = self.stack.len() - 1;
                    if !self.stack[top].made && self.stack[top].kind != kinds::QUOTE {
                        self.make_holder(top, InlineText::new());
                    }
                }
                _ => {}
            }
            let Some(entry) = self.stack.pop() else { break };
            if let Some(count) = self.counts.get_mut(&entry.name) {
                *count = count.saturating_sub(1);
            }
            while self.lists.last().is_some_and(|open| *open >= self.stack.len()) {
                self.lists.pop();
            }
        }
    }

    fn close(&mut self, name: &str) {
        if self.counts.get(name).copied().unwrap_or(0) == 0 {
            return;
        }
        if let Some(at) = self.stack.iter().rposition(|entry| entry.name == name) {
            self.close_to(at);
        }
    }

    fn open(&mut self, name: String, inside: &str) {
        if self.in_table() && self.table_part(&name, inside) {
            return;
        }
        let Some(role) = role_of(&name) else {
            if !name.is_empty() {
                self.notes.note(format!("<{name}>"));
            }
            return;
        };
        let void = inside.trim_end().ends_with('/');
        match name.as_str() {
            "br" => return self.line_break(),
            "hr" => {
                if !self.in_table() {
                    self.hard_boundary();
                    let parent = self.parent();
                    self.make(parent, kinds::DIVIDER, Vec::new(), InlineText::new());
                }
                return;
            }
            "img" => {
                self.notes.note("image");
                return;
            }
            "input" => return self.checkbox(inside),
            "time" if !void => {
                if let Some(date) = attribute(inside, "datetime").and_then(Date::parse) {
                    let atom = InlineText::atom(date_atom(date), self.top_marks());
                    self.sink().put(atom);
                    self.push(name, role, inside);
                    if let Some(top) = self.stack.last_mut() {
                        top.skip = true;
                    }
                    return;
                }
            }
            "li" => {
                // An item ends the item before it in the same list.
                if let Some(at) = self.lists.last().copied()
                    && self.stack[at].name == "li"
                {
                    self.close_to(at);
                }
            }
            _ => {}
        }
        if self.in_table() {
            // Inside a table cell, blocks are words in its text.
            if role != Role::Inline {
                self.sink().space = true;
            }
            if role == Role::Table
                && let Some(table) = self.tables.last_mut()
            {
                table.nested += 1;
            }
        } else {
            match role {
                Role::Soft => self.soft_boundary(),
                Role::Hard | Role::Table => self.hard_boundary(),
                Role::Holder if name == "blockquote" => self.hard_boundary(),
                Role::Holder => self.flush(),
                Role::Inline => {}
            }
        }
        if role == Role::Table && !self.in_table() {
            self.tables.push(crate::html_in_table::TableRead::default());
        }
        if !void {
            self.push(name, role, inside);
        }
    }

    /// A to-do's box: an item not made yet, with no text so far, becomes
    /// a to-do, checked or not.
    fn checkbox(&mut self, inside: &str) {
        let is_box = attribute(inside, "type").is_some_and(|t| t.eq_ignore_ascii_case("checkbox"));
        if !is_box || self.in_table() || !self.pending.text.is_empty() {
            return;
        }
        let Some(at) = self.unmade_holder() else { return };
        let entry = &mut self.stack[at];
        if entry.kind != kinds::QUOTE {
            entry.kind = kinds::TODO;
            entry.checked = Some(attribute(inside, "checked").is_some());
        }
    }

    fn line_break(&mut self) {
        if self.in_table() {
            // A cell keeps its line breaks, as the export writes them.
            self.sink().line_break();
        } else if matches!(self.stack.last().map(|e| &e.leaf), Some(Leaf::Code(_))) {
            self.pending.raw("\n");
        } else {
            self.pending.line_break();
        }
    }

    fn text(&mut self, raw: &str) {
        if self.stack.last().is_some_and(|entry| entry.skip) {
            return;
        }
        let text = decode(raw);
        let code = matches!(self.stack.last().map(|e| &e.leaf), Some(Leaf::Code(_)));
        if code && !self.in_table() {
            let text = match std::mem::take(&mut self.pre_start) {
                true => text.strip_prefix("\r\n").or(text.strip_prefix('\n')).unwrap_or(&text),
                false => &text,
            };
            self.pending.raw(text);
            return;
        }
        self.pre_start = false;
        let marks = self.top_marks();
        self.sink().words(&text, &marks);
    }

    fn read(&mut self, source: &str) {
        for token in Lexer::new(source) {
            match token {
                Token::Open { name, inside } => self.open(name, inside),
                Token::Close(name) => self.close_part(&name),
                Token::Text(text) => self.text(text),
                Token::Dropped(name) => self.notes.note(name),
            }
        }
        self.close_to(0);
        self.flush();
    }

    fn close_part(&mut self, name: &str) {
        if self.in_table() && self.table_end_part(name) {
            return;
        }
        self.close(name);
    }
}

/// Reads HTML into a document under `limits`, with notes on what was
/// left out or changed.
pub(crate) fn read_html(
    source: &str,
    registry: Arc<Registry>,
    ids: &mut dyn IdSource,
    limits: Limits,
) -> (Imported, Notes) {
    let mut html = HtmlReader::new(Document::with_limits(registry, limits), ids);
    html.read(source);
    let notes = html.notes;
    (Imported { doc: html.reader.doc, cut: html.reader.cut }, notes)
}

/// Reads HTML into a document: what the model has is kept, through the
/// allow-list; any other element is left out with its text kept, and
/// scripts, styles and the like with all they hold. Held to the default
/// limits, with no size check; [`from_html_with_limits`] takes the
/// caller's.
pub fn from_html(source: &str, registry: Arc<Registry>, ids: &mut dyn IdSource) -> Document {
    read_html(source, registry, ids, Limits::default()).0.doc
}

/// Reads HTML as [`from_html`] does, held to `limits`: input longer
/// than `limits.paste_bytes` is refused, and the result names the
/// blocks whose text was cut to the text limit.
pub fn from_html_with_limits(
    source: &str,
    registry: Arc<Registry>,
    ids: &mut dyn IdSource,
    limits: Limits,
) -> Result<Imported, FormatError> {
    if source.len() > limits.paste_bytes {
        return Err(FormatError::TooLarge);
    }
    Ok(read_html(source, registry, ids, limits).0)
}
