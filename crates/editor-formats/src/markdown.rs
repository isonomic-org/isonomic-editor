// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::ops::Range;

use editor_model::{
    ATOM_CHAR, Block, BlockId, Content, Document, InlineText, Marks, PropValue, Run, kinds,
};

use crate::json::{block_to_json, prop_text};

/// The info-string prefix of a fenced block that carries a block
/// with no Markdown form, as canonical JSON.
pub(crate) const FENCE_TAG: &str = "isonomic:";

fn escape(text: &str, out: &mut String) {
    for ch in text.chars() {
        match ch {
            '\\' | '`' | '*' | '_' | '[' | ']' | '~' | '<' | '=' => {
                out.push('\\');
                out.push(ch);
            }
            ATOM_CHAR => {}
            other => out.push(other),
        }
    }
}

/// Escapes a block marker at the start of each line of a paragraph's
/// written text, after any leading spaces, so that it reads back as a
/// paragraph: a leading `-`, `+`, `#` or `>`, and the `.` after leading
/// digits. The reader turns each escape back into the plain character.
fn guard_start(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    for (index, line) in text.split('\n').enumerate() {
        if index > 0 {
            out.push('\n');
        }
        let body = line.trim_start();
        out.push_str(&line[..line.len() - body.len()]);
        let digits = body.bytes().take_while(u8::is_ascii_digit).count();
        if body.starts_with(['-', '+', '#', '>']) {
            out.push('\\');
            out.push_str(body);
        } else if digits > 0 && body[digits..].starts_with('.') {
            out.push_str(&body[..digits]);
            out.push('\\');
            out.push_str(&body[digits..]);
        } else {
            out.push_str(body);
        }
    }
    out
}

/// A mark written as a pair of delimiters around its text.
#[derive(Clone, PartialEq)]
enum Wrap {
    Link(String),
    Bold,
    Italic,
    Strike,
    Underline,
    Highlight,
}

impl Wrap {
    /// The wraps a run's marks call for, outermost first.
    fn of(marks: &Marks) -> Vec<Wrap> {
        let mut wraps = Vec::new();
        if let Some(url) = &marks.link {
            wraps.push(Wrap::Link(url.clone()));
        }
        let flags = [
            (marks.bold, Wrap::Bold),
            (marks.italic, Wrap::Italic),
            (marks.strike, Wrap::Strike),
            (marks.underline, Wrap::Underline),
            (marks.highlight.is_some(), Wrap::Highlight),
        ];
        wraps.extend(flags.into_iter().filter(|(on, _)| *on).map(|(_, wrap)| wrap));
        wraps
    }

    /// The opening delimiter. Italic is `*`, or `_` where `*` would
    /// run into the asterisks of bold (`**_a_**`, `_a_**b**`).
    fn open(&self, underscore: bool, out: &mut String) {
        out.push_str(match self {
            Wrap::Link(_) => "[",
            Wrap::Bold => "**",
            Wrap::Italic if underscore => "_",
            Wrap::Italic => "*",
            Wrap::Strike => "~~",
            Wrap::Underline => "<u>",
            Wrap::Highlight => "==",
        });
    }

    fn close(&self, underscore: bool, out: &mut String) {
        match self {
            Wrap::Link(url) => out.push_str(&format!("]({})", url.replace(')', "%29"))),
            Wrap::Underline => out.push_str("</u>"),
            other => other.open(underscore, out),
        }
    }
}

enum Token {
    Open(Wrap),
    Close(Wrap),
    Text(String),
}

fn is_bold(token: Option<&Token>) -> bool {
    matches!(token, Some(Token::Open(Wrap::Bold) | Token::Close(Wrap::Bold)))
}

/// A run's text, escaped.
fn run_text(text: &InlineText, span: Range<usize>, run: &Run) -> String {
    let mut out = String::new();
    match (&run.atom, run.marks.code) {
        (Some(atom), _) => {
            let label = atom.attrs.get("label").map(prop_text).unwrap_or_else(|| atom.kind.clone());
            escape(&format!("@{label}"), &mut out);
        }
        (None, true) => {
            out.push('`');
            out.push_str(&text.text()[span].replace('`', "'"));
            out.push('`');
        }
        (None, false) => escape(&text.text()[span], &mut out),
    }
    out
}

/// Which delimiters of italic pairs are written as `_`: both of a pair
/// where either one touches a bold delimiter.
fn underscores(tokens: &[Token]) -> Vec<bool> {
    let mut underscore = vec![false; tokens.len()];
    let mut starts = Vec::new();
    for (at, token) in tokens.iter().enumerate() {
        match token {
            Token::Open(Wrap::Italic) => starts.push(at),
            Token::Close(Wrap::Italic) => {
                let Some(start) = starts.pop() else { continue };
                let touches = [start, at].iter().any(|&index| {
                    is_bold(index.checked_sub(1).and_then(|before| tokens.get(before)))
                        || is_bold(tokens.get(index + 1))
                });
                underscore[start] = touches;
                underscore[at] = touches;
            }
            _ => {}
        }
    }
    underscore
}

/// Inline Markdown for rich text. A mark stays open across runs that
/// share it, so each marked stretch is one pair of delimiters and the
/// pairs nest: `**a *b* c**`, not a pair per run.
pub(crate) fn inline(text: &InlineText) -> String {
    let mut tokens = Vec::new();
    let mut open: Vec<Wrap> = Vec::new();
    for (span, run) in text.spans() {
        let wanted = Wrap::of(&run.marks);
        // Keep the open wraps from the outermost in while the run
        // still has them; close the rest, innermost first.
        let keep = open.iter().take_while(|wrap| wanted.contains(wrap)).count();
        tokens.extend(open.drain(keep..).rev().map(Token::Close));
        for wrap in wanted {
            if !open.contains(&wrap) {
                tokens.push(Token::Open(wrap.clone()));
                open.push(wrap);
            }
        }
        tokens.push(Token::Text(run_text(text, span, run)));
    }
    tokens.extend(open.drain(..).rev().map(Token::Close));
    let mut out = String::new();
    for (token, underscore) in tokens.iter().zip(underscores(&tokens)) {
        match token {
            Token::Open(wrap) => wrap.open(underscore, &mut out),
            Token::Close(wrap) => wrap.close(underscore, &mut out),
            Token::Text(text) => out.push_str(text),
        }
    }
    out
}

fn fence_for(body: &str) -> String {
    let longest = body.split(|ch| ch != '`').map(str::len).max().unwrap_or(0);
    "`".repeat(longest.max(2) + 1)
}

fn write_block(doc: &Document, block: &Block, number: usize, indent: usize, out: &mut String) {
    let pad = " ".repeat(indent);
    let text = match &block.content {
        Content::Inline(text) => inline(text),
        Content::Plain(text) => text.clone(),
        Content::None => String::new(),
    };
    let int = |key: &str| block.props.get(key).and_then(PropValue::as_int);
    let flag = |key: &str| block.props.get(key).and_then(PropValue::as_bool).unwrap_or(false);
    let known = doc.registry().is_known(&block.kind);
    match block.kind.as_str() {
        kinds::PARAGRAPH if known => out.push_str(&format!("{pad}{}\n\n", guard_start(&text))),
        kinds::HEADING if known => {
            let level = int("level").unwrap_or(1).clamp(1, 3) as usize;
            out.push_str(&format!("{pad}{} {text}\n\n", "#".repeat(level)));
        }
        kinds::BULLETED if known => out.push_str(&format!("{pad}- {text}\n")),
        kinds::NUMBERED if known => out.push_str(&format!("{pad}{number}. {text}\n")),
        kinds::TODO if known => {
            let mark = if flag("checked") { "x" } else { " " };
            out.push_str(&format!("{pad}- [{mark}] {text}\n"));
        }
        kinds::QUOTE if known => {
            for line in text.split('\n') {
                out.push_str(&format!("{pad}> {line}\n"));
            }
            out.push('\n');
        }
        kinds::DIVIDER if known => out.push_str(&format!("{pad}---\n\n")),
        kinds::CODE if known => {
            let fence = fence_for(&text);
            let language = block.props.get("language").map(prop_text).unwrap_or_default();
            out.push_str(&format!("{pad}{fence}{language}\n"));
            for line in text.split('\n') {
                out.push_str(&format!("{pad}{line}\n"));
            }
            out.push_str(&format!("{pad}{fence}\n\n"));
        }
        other => {
            // No Markdown form: the whole block, children included,
            // travels as canonical JSON in a tagged fence.
            let body = serde_json::to_string(&block_to_json(doc, block)).unwrap_or_default();
            let fence = fence_for(&body);
            out.push_str(&format!("{pad}{fence}{FENCE_TAG}{other}\n{pad}{body}\n{pad}{fence}\n\n"));
            return;
        }
    }
    write_blocks(doc, &block.children, indent + 2, out);
}

fn is_list(block: &Block) -> bool {
    [kinds::BULLETED, kinds::NUMBERED, kinds::TODO].iter().any(|kind| block.kind.is(kind))
}

fn write_blocks(doc: &Document, ids: &[BlockId], indent: usize, out: &mut String) {
    let mut number = 0;
    let mut in_list = false;
    let mut previous: Option<&Block> = None;
    for block in ids.iter().filter_map(|id| doc.get(*id)) {
        number = if block.kind.is(kinds::NUMBERED) { number + 1 } else { 0 };
        // A blank line ends a list, and at the top level separates
        // lists of different kinds.
        let changed = previous.is_some_and(|before| before.kind != block.kind);
        if in_list && (!is_list(block) || (indent == 0 && changed)) {
            out.push('\n');
        }
        in_list = is_list(block);
        previous = Some(block);
        write_block(doc, block, number, indent, out);
    }
    if in_list && indent == 0 {
        out.push('\n');
    }
}

/// Markdown for the document. Blocks with no Markdown form are
/// written as tagged fenced blocks so they survive a round trip.
pub fn to_markdown(doc: &Document) -> String {
    let mut out = String::new();
    write_blocks(doc, doc.root(), 0, &mut out);
    let trimmed = out.trim_end().len();
    out.truncate(trimmed);
    out.push('\n');
    out
}
