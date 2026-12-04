// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! HTML import through an allow-list. Known block and inline elements
//! map to blocks and marks; scripts, styles, frames, embedded objects,
//! templates, the head and comments are dropped with their content;
//! any other element is unwrapped and its text kept.

use std::collections::HashMap;
use std::sync::Arc;

use editor_model::{
    ATOM_CHAR, BlockDraft, BlockId, Document, IdSource, InlineText, Marks, Op, PropValue, Registry,
    Run, kinds,
};

use crate::html_tags::{BREAKS, DROPPED, Owner, Role, VOID, language, mark_for};
use crate::html_tokens::{Token, Tokens, decode};

/// Open elements kept; deeper ones are unwrapped.
const MAX_OPEN: usize = 256;

struct Open {
    name: String,
    role: Role,
    marks: Marks,
    /// For an item, its block once made; `Err` when it was refused.
    block: Option<Result<BlockId, ()>>,
    todo: Option<bool>,
    language: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Gap {
    None,
    Space,
    Line,
}

/// The text block being read: its owner's index on the open stack.
struct Pending {
    owner: Option<usize>,
    text: String,
    runs: Vec<Run>,
    gap: Gap,
    /// The marks of the text the gap followed.
    gap_marks: Marks,
}

impl Pending {
    fn push(&mut self, text: &str, marks: &Marks) {
        if text.is_empty() {
            return;
        }
        self.text.push_str(text);
        match self.runs.last_mut() {
            Some(last) if last.marks == *marks => last.len += text.len(),
            _ => self.runs.push(Run { len: text.len(), marks: marks.clone(), atom: None }),
        }
    }

    fn inline(self) -> InlineText {
        InlineText::from_runs(self.text, self.runs).unwrap_or_default()
    }
}

struct Reader<'a> {
    doc: Document,
    ids: &'a mut dyn IdSource,
    open: Vec<Open>,
    /// Stack indices of the open elements that own text.
    owners: Vec<usize>,
    counts: HashMap<String, usize>,
    pending: Option<Pending>,
    /// A dropped element being skipped, and how deep in it we are.
    skip: Option<(String, usize)>,
    /// Directly after a `<pre>`, where one newline is ignored.
    pre_fresh: bool,
}

impl Reader<'_> {
    fn marks(&self) -> Marks {
        self.open.last().map(|open| open.marks.clone()).unwrap_or_default()
    }

    /// The nearest open element that owns text.
    fn owner(&self) -> Option<usize> {
        self.owners.last().copied()
    }

    fn in_pre(&self) -> bool {
        self.owner().is_some_and(|at| self.open[at].role == Role::Pre)
    }

    fn insert(&mut self, parent: Option<BlockId>, draft: BlockDraft) -> Result<BlockId, ()> {
        let id = draft.id;
        let index = self.doc.children(parent).len();
        self.doc
            .apply(&Op::InsertBlock { parent, index, block: draft })
            .map(|()| id)
            .map_err(|_| ())
    }

    /// The block that holds blocks opened below stack index `below`:
    /// the nearest item, made now if it has no block yet.
    fn parent_below(&mut self, below: usize) -> Result<Option<BlockId>, ()> {
        let at = self.open[..below.min(self.open.len())]
            .iter()
            .rposition(|open| open.role == Role::Item);
        match at {
            Some(at) => self.ensure_item(at).map(Some),
            None => Ok(None),
        }
    }

    fn ensure_item(&mut self, at: usize) -> Result<BlockId, ()> {
        if self.pending.as_ref().is_some_and(|pending| pending.owner == Some(at)) {
            self.flush();
        }
        if let Some(made) = self.open[at].block {
            return made;
        }
        let made = self.make(at, InlineText::new());
        self.open[at].block = Some(made);
        made
    }

    /// Makes the block for the text owner at `at`.
    fn make(&mut self, at: usize, text: InlineText) -> Result<BlockId, ()> {
        let parent = self.parent_below(at)?;
        let open = &self.open[at];
        let list = || {
            self.open[..at].iter().rev().find_map(|open| match open.role {
                Role::List(kind) => Some(kind),
                _ => None,
            })
        };
        let kind = match open.role {
            Role::Item if open.todo.is_some() => kinds::TODO,
            Role::Item => list().unwrap_or(kinds::BULLETED),
            Role::Text(Owner::Heading(_)) => kinds::HEADING,
            Role::Text(Owner::Quote) => kinds::QUOTE,
            Role::Pre => kinds::CODE,
            _ => kinds::PARAGRAPH,
        };
        let mut draft = BlockDraft::new(self.ids.next_id(), kind).text(text);
        if let Some(checked) = open.todo.filter(|_| open.role == Role::Item) {
            draft = draft.prop("checked", PropValue::Bool(checked));
        }
        if let Role::Text(Owner::Heading(level)) = open.role {
            draft = draft.prop("level", PropValue::Int(level));
        }
        if let Some(language) = open.language.as_ref().filter(|_| open.role == Role::Pre) {
            draft = draft.prop("language", language.as_str());
        }
        self.insert(parent, draft)
    }

    /// Ends the text block being read.
    fn flush(&mut self) {
        let Some(mut pending) = self.pending.take() else { return };
        let pre = pending.owner.is_some_and(|at| self.open[at].role == Role::Pre);
        let keep = if pre {
            pending.text.strip_suffix('\n').map_or(pending.text.len(), str::len)
        } else {
            pending.text.trim_end_matches('\n').len()
        };
        let mut cut = pending.text.len() - keep;
        pending.text.truncate(keep);
        while cut > 0
            && let Some(last) = pending.runs.last_mut()
        {
            let take = cut.min(last.len);
            last.len -= take;
            cut -= take;
            if last.len == 0 {
                pending.runs.pop();
            }
        }
        let Some(at) = pending.owner else {
            if !pending.text.is_empty() {
                let draft =
                    BlockDraft::new(self.ids.next_id(), kinds::PARAGRAPH).text(pending.inline());
                let _ = self.insert(None, draft);
            }
            return;
        };
        let text = pending.inline();
        match self.open[at].block {
            Some(Ok(id)) => {
                let end = self.doc.get(id).map_or(0, |block| block.content.len());
                let _ = self.doc.apply(&Op::ReplaceText { id, range: end..end, with: text });
            }
            Some(Err(())) => {}
            None if self.open[at].role == Role::Item => {
                let made = self.make(at, text);
                self.open[at].block = Some(made);
            }
            None if !text.is_empty() || pre => {
                let _ = self.make(at, text);
            }
            None => {}
        }
    }

    /// The text block for new text, started if need be.
    fn pending(&mut self) -> &mut Pending {
        let owner = self.owner();
        if self.pending.as_ref().is_some_and(|pending| pending.owner != owner) {
            self.flush();
        }
        self.pending.get_or_insert_with(|| Pending {
            owner,
            text: String::new(),
            runs: Vec::new(),
            gap: Gap::None,
            gap_marks: Marks::default(),
        })
    }

    fn text(&mut self, raw: &str) {
        let mut text = String::new();
        decode(raw, &mut text);
        text.retain(|ch| ch != ATOM_CHAR && ch != '\0');
        let marks = self.marks();
        if self.in_pre() {
            let fresh = std::mem::take(&mut self.pre_fresh);
            let body = if fresh && self.pending.is_none() {
                text.strip_prefix("\r\n").or_else(|| text.strip_prefix('\n')).unwrap_or(&text)
            } else {
                &text
            };
            let body = body.replace("\r\n", "\n");
            self.pending().push(&body, &Marks::default());
            return;
        }
        self.pre_fresh = false;
        let blank = text.bytes().all(|b| b.is_ascii_whitespace());
        if blank && self.pending.as_ref().is_none_or(|pending| pending.owner != self.owner()) {
            return;
        }
        let pending = self.pending();
        let mut out = String::new();
        for ch in text.chars() {
            if ch.is_ascii_whitespace() {
                if pending.gap == Gap::None {
                    pending.push(&out, &marks);
                    out.clear();
                    pending.gap_marks = marks.clone();
                }
                pending.gap = pending.gap.max(Gap::Space);
                continue;
            }
            if pending.gap != Gap::None && !pending.text.is_empty() && !pending.text.ends_with('\n')
            {
                let gap = if pending.gap == Gap::Line { "\n" } else { " " };
                let gap_marks = std::mem::take(&mut pending.gap_marks);
                pending.push(gap, &gap_marks);
            }
            pending.gap = Gap::None;
            out.push(ch);
        }
        pending.push(&out, &marks);
    }

    fn line_break(&mut self) {
        let marks = self.marks();
        let pending = self.pending();
        pending.gap = Gap::None;
        pending.push("\n", &marks);
    }

    /// A line or space between parts of one text block.
    fn separate(&mut self) {
        let line = self.owner().is_some_and(|at| self.open[at].role == Role::Text(Owner::Quote));
        if let Some(pending) = self.pending.as_mut().filter(|pending| !pending.text.is_empty()) {
            if pending.gap == Gap::None {
                pending.gap_marks = Marks::default();
            }
            pending.gap = pending.gap.max(if line { Gap::Line } else { Gap::Space });
        }
    }

    fn divider(&mut self) {
        self.flush();
        if let Ok(parent) = self.parent_below(self.open.len()) {
            let draft = BlockDraft::new(self.ids.next_id(), kinds::DIVIDER);
            let _ = self.insert(parent, draft);
        }
    }

    fn checkbox(&mut self, token: &Token) {
        let is_box = token.attr("type").is_some_and(|ty| ty.eq_ignore_ascii_case("checkbox"));
        let Some(at) = self.owner().filter(|at| is_box && self.open[*at].role == Role::Item) else {
            return;
        };
        let started =
            self.pending.as_ref().is_some_and(|p| p.owner == Some(at) && !p.text.is_empty());
        if self.open[at].block.is_none() && !started {
            self.open[at].todo = Some(token.attr("checked").is_some());
        }
    }

    /// Closes the open elements down to and including `at`.
    fn close_to(&mut self, at: usize) {
        while self.open.len() > at {
            let top = self.open.len() - 1;
            match self.open[top].role {
                Role::Item => {
                    let _ = self.ensure_item(top);
                }
                Role::Text(_) | Role::Pre => {
                    if self.pending.as_ref().is_some_and(|pending| pending.owner == Some(top)) {
                        self.flush();
                    }
                }
                Role::Break => self.flush(),
                Role::Gap => self.separate(),
                Role::Inline | Role::List(_) => {}
            }
            if self.owners.last() == Some(&top) {
                self.owners.pop();
            }
            if let Some(open) = self.open.pop()
                && let Some(count) = self.counts.get_mut(&open.name)
            {
                *count = count.saturating_sub(1);
            }
        }
    }

    /// A block-level start tag closes an open paragraph, as in HTML.
    fn close_paragraph(&mut self) {
        if let Some(at) =
            self.owner().filter(|at| self.open[*at].role == Role::Text(Owner::Paragraph))
        {
            self.close_to(at);
        }
    }

    fn start(&mut self, name: String, token: &Token, closed: bool) {
        if let Some((skipped, depth)) = &mut self.skip {
            if *skipped == name && !closed {
                *depth += 1;
            }
            return;
        }
        if DROPPED.contains(&name.as_str()) {
            if !closed {
                self.skip = Some((name, 1));
            }
            return;
        }
        let block_level = matches!(name.as_str(), "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6")
            || matches!(name.as_str(), "blockquote" | "pre" | "ul" | "ol" | "li" | "hr")
            || BREAKS.contains(&name.as_str());
        if block_level && !self.in_pre() {
            self.close_paragraph();
        }
        let in_text = self.owner().is_some();
        match name.as_str() {
            "br" => return self.line_break(),
            "hr" if !self.in_pre() => return self.divider(),
            "input" => return self.checkbox(token),
            void if VOID.contains(&void) => return,
            _ if closed || self.open.len() >= MAX_OPEN => return,
            _ => {}
        }
        let mut marks = self.marks();
        let mut language_here = None;
        let role = match name.as_str() {
            _ if self.in_pre() => {
                if name == "code" {
                    let class = language(token.attr("class"));
                    if let Some(at) = self.owner() {
                        let pre = &mut self.open[at];
                        pre.language = pre.language.take().or(class);
                    }
                }
                Role::Inline
            }
            "ul" => Role::List(kinds::BULLETED),
            "ol" => Role::List(kinds::NUMBERED),
            "li" => {
                let item = self.open.iter().rposition(|open| open.role == Role::Item);
                let list = self.open.iter().rposition(|open| matches!(open.role, Role::List(_)));
                if let Some(item) = item.filter(|item| list.is_none_or(|list| list < *item)) {
                    self.close_to(item);
                }
                self.flush();
                Role::Item
            }
            "pre" => {
                self.flush();
                language_here = language(token.attr("class"));
                self.pre_fresh = true;
                Role::Pre
            }
            "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "blockquote"
                if self.owner().is_some() =>
            {
                self.separate();
                Role::Gap
            }
            "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "blockquote" => {
                self.flush();
                Role::Text(match name.as_bytes() {
                    [b'h', level] => Owner::Heading(i64::from(level - b'0').min(3)),
                    b"blockquote" => Owner::Quote,
                    _ => Owner::Paragraph,
                })
            }
            _ if BREAKS.contains(&name.as_str()) && in_text => {
                self.separate();
                Role::Gap
            }
            _ if BREAKS.contains(&name.as_str()) => {
                self.flush();
                Role::Break
            }
            _ => {
                if let Some(mark) = mark_for(&name, token) {
                    marks = marks.with(mark);
                }
                Role::Inline
            }
        };
        *self.counts.entry(name.clone()).or_default() += 1;
        if matches!(role, Role::Item | Role::Text(_) | Role::Pre) {
            self.owners.push(self.open.len());
        }
        self.open.push(Open {
            name,
            role,
            marks,
            block: None,
            todo: None,
            language: language_here,
        });
    }

    fn end(&mut self, name: &str) {
        if let Some((skipped, depth)) = &mut self.skip {
            if skipped == name {
                *depth -= 1;
                if *depth == 0 {
                    self.skip = None;
                }
            }
            return;
        }
        self.pre_fresh = false;
        if name == "br" {
            return self.line_break();
        }
        if self.counts.get(name).is_none_or(|count| *count == 0) {
            return;
        }
        if let Some(at) = self.open.iter().rposition(|open| open.name == name) {
            self.close_to(at);
        }
    }
}

/// Reads HTML into a document. Any input is accepted: elements off the
/// allow-list are unwrapped or dropped, and a block the document's
/// limits refuse is left out. Input past the import size limit is cut.
pub fn from_html(html: &str, registry: Arc<Registry>, ids: &mut dyn IdSource) -> Document {
    let doc = Document::new(registry);
    let mut cut = html.len().min(doc.limits().paste_bytes);
    while !html.is_char_boundary(cut) {
        cut -= 1;
    }
    let mut reader = Reader {
        doc,
        ids,
        open: Vec::new(),
        owners: Vec::new(),
        counts: HashMap::new(),
        pending: None,
        skip: None,
        pre_fresh: false,
    };
    for token in Tokens::new(&html[..cut]) {
        match &token {
            Token::Text(text) => {
                if reader.skip.is_none() {
                    reader.text(text);
                }
            }
            Token::Start { name, closed, .. } => reader.start(name.clone(), &token, *closed),
            Token::End(name) => reader.end(name),
        }
    }
    reader.close_to(0);
    reader.flush();
    reader.doc
}
