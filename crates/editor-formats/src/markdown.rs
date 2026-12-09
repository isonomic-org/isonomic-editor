// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::ops::Range;

use editor_model::{
    ATOM_CHAR, Block, BlockId, Content, Document, InlineText, Marks, PropValue, Run, kinds,
};

use crate::json::{block_to_json, prop_text};
use crate::markdown_lines::is_divider;

/// The line an empty paragraph is written as, which most Markdown
/// readers show as an empty line. A paragraph line with this text is
/// written escaped.
pub(crate) const EMPTY_PARAGRAPH: &str = "&nbsp;";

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
        if body.starts_with(['-', '+', '#', '>']) || body.trim() == EMPTY_PARAGRAPH {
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

/// A link's address as it is written between the parentheses. One
/// that holds whitespace, a parenthesis, an angle bracket or a
/// backslash is written in angle brackets, with each angle bracket and
/// backslash in it escaped; the reader takes the escapes out again.
fn address(url: &str, out: &mut String) {
    if !url.contains(|ch: char| ch.is_whitespace() || "()<>\\".contains(ch)) {
        out.push_str(url);
        return;
    }
    out.push('<');
    for ch in url.chars() {
        if "<>\\".contains(ch) {
            out.push('\\');
        }
        out.push(ch);
    }
    out.push('>');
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

    /// The opening delimiter. Italic is `*` and bold `**`, or `_` and
    /// `__` where asterisks would run together (see [`underscores`]).
    fn open(&self, underscore: bool, out: &mut String) {
        out.push_str(match self {
            Wrap::Link(_) => "[",
            Wrap::Bold if underscore => "__",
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
            Wrap::Link(url) => {
                out.push_str("](");
                address(url, out);
                out.push(')');
            }
            Wrap::Underline => out.push_str("</u>"),
            other => other.open(underscore, out),
        }
    }
}

enum Token {
    Open(Wrap),
    Close(Wrap),
    Text(String),
    /// Code text as it is, written as one code span.
    Code(String),
}

/// A code span: between a run of backticks longer than any in `code`,
/// with a space inside each end when `code` starts or ends with a
/// backtick, or starts and ends with a space, since the reader takes
/// one space off each end of such a span.
fn code_span(code: &str, out: &mut String) {
    let longest = code.split(|ch| ch != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat(longest + 1);
    let spaced = code.starts_with(' ') && code.ends_with(' ') && code.bytes().any(|b| b != b' ');
    let pad = if code.starts_with('`') || code.ends_with('`') || spaced { " " } else { "" };
    out.push_str(&format!("{fence}{pad}{code}{pad}{fence}"));
}

fn is_bold(token: Option<&Token>) -> bool {
    matches!(token, Some(Token::Open(Wrap::Bold) | Token::Close(Wrap::Bold)))
}

/// A run's text: escaped, or as code.
fn run_text(text: &InlineText, span: Range<usize>, run: &Run) -> Token {
    let mut out = String::new();
    match (&run.atom, run.marks.code) {
        (Some(atom), _) => {
            let label = atom.attrs.get("label").map(prop_text).unwrap_or_else(|| atom.kind.clone());
            escape(&format!("@{label}"), &mut out);
        }
        (None, true) => return Token::Code(text.text()[span].to_owned()),
        (None, false) => escape(&text.text()[span], &mut out),
    }
    Token::Text(out)
}

/// The italic and bold pairs among `tokens`: where each opens and
/// closes, and whether it is italic.
fn pairs(tokens: &[Token]) -> Vec<(usize, usize, bool)> {
    let mut pairs = Vec::new();
    let mut starts: Vec<(usize, &Wrap)> = Vec::new();
    for (at, token) in tokens.iter().enumerate() {
        match token {
            Token::Open(wrap @ (Wrap::Italic | Wrap::Bold)) => starts.push((at, wrap)),
            Token::Close(wrap @ (Wrap::Italic | Wrap::Bold)) => {
                if let Some(index) = starts.iter().rposition(|(_, open)| *open == wrap) {
                    let (start, _) = starts.remove(index);
                    pairs.push((start, at, *wrap == Wrap::Italic));
                }
            }
            _ => {}
        }
    }
    pairs
}

/// Whether the text next to the delimiter at `at`, on the side away
/// from what it marks, is a letter or digit: an underscore there would
/// be inside a word, which the reader does not take as a delimiter.
fn in_word(tokens: &[Token], at: usize, before: bool) -> bool {
    let next =
        if before { at.checked_sub(1).and_then(|at| tokens.get(at)) } else { tokens.get(at + 1) };
    let Some(Token::Text(text)) = next else { return false };
    let ch = if before { text.chars().next_back() } else { text.chars().next() };
    ch.is_some_and(char::is_alphanumeric)
}

/// Which italic and bold delimiters are written with underscores, so
/// that no asterisks of italic and bold run together where the reader
/// could pair them otherwise. An italic pair that touches bold is
/// written `_a_` where no letter or digit stands outside it; failing
/// that, a bold pair it touches is written `__a__` where none stands
/// outside that. Where neither can be, the asterisks run together in a
/// way the reader still pairs as written (`x*a***b**y`).
fn underscores(tokens: &[Token]) -> Vec<bool> {
    let mut underscore = vec![false; tokens.len()];
    let pairs = pairs(tokens);
    let free =
        |start: usize, end: usize| !in_word(tokens, start, true) && !in_word(tokens, end, false);
    let near = |at: usize| [at.wrapping_sub(1), at + 1];
    let mut italic_at = vec![false; tokens.len()];
    for &(start, end, italic) in &pairs {
        italic_at[start] = italic;
        italic_at[end] = italic;
    }
    let is_italic = |at: usize| italic_at.get(at).copied().unwrap_or(false);
    for &(start, end, italic) in &pairs {
        let touches =
            [start, end].iter().flat_map(|&at| near(at)).any(|at| is_bold(tokens.get(at)));
        if italic && touches && free(start, end) {
            underscore[start] = true;
            underscore[end] = true;
        }
    }
    for &(start, end, italic) in &pairs {
        let around: Vec<usize> =
            [start, end].iter().flat_map(|&at| near(at)).filter(|&at| is_italic(at)).collect();
        let starred = around.iter().any(|&at| !underscore[at]);
        let dashed = around.iter().any(|&at| underscore[at]);
        if !italic && starred && !dashed && free(start, end) {
            underscore[start] = true;
            underscore[end] = true;
        }
    }
    underscore
}

impl Wrap {
    /// Whether the delimiters open or close a mark only next to text
    /// that is not whitespace (`** b**` is not bold).
    fn flanked(&self) -> bool {
        matches!(self, Wrap::Bold | Wrap::Italic | Wrap::Strike | Wrap::Underline)
    }
}

/// Moves whitespace that would sit just inside a flanked delimiter to
/// the outside of it: `a** b**` becomes `a **b**`, `**a **b` becomes
/// `**a** b`. Whitespace at the start of a text goes before the opening
/// delimiters right before it, whitespace at its end after the closing
/// delimiters right after it. That whitespace is then written without
/// those marks, and a pair left with nothing between it is dropped.
fn flank(mut tokens: Vec<Token>) -> Vec<Token> {
    // Each pass moves whitespace out by at least one delimiter, and
    // marks nest at most a few deep, so this ends after a few passes.
    // The bound only guards against a mistake here.
    for _ in 0..16 {
        let (moved, opened) = move_out(tokens, str::trim_start, true);
        let moved = tidy(moved);
        let (moved, closed) = move_out(moved.into_iter().rev().collect(), str::trim_end, false);
        tokens = tidy(moved.into_iter().rev().collect());
        if !opened && !closed {
            break;
        }
    }
    tokens
}

/// Drops each pair of delimiters with nothing between them and joins
/// adjacent texts.
fn tidy(tokens: Vec<Token>) -> Vec<Token> {
    let mut out: Vec<Token> = Vec::with_capacity(tokens.len());
    for token in tokens {
        match (&token, out.last_mut()) {
            (Token::Close(wrap), Some(Token::Open(open))) if wrap == open => {
                out.pop();
            }
            (Token::Text(text), Some(Token::Text(before)))
            | (Token::Code(text), Some(Token::Code(before))) => before.push_str(text),
            _ => out.push(token),
        }
    }
    out
}

/// One pass of [`flank`] over `tokens`, which are reversed when
/// `opening` is false so that the delimiters after a text come before
/// it. `trim` cuts the whitespace on the side facing the delimiters.
fn move_out(tokens: Vec<Token>, trim: fn(&str) -> &str, opening: bool) -> (Vec<Token>, bool) {
    let mut out: Vec<Token> = Vec::with_capacity(tokens.len());
    let mut changed = false;
    for token in tokens {
        let Token::Text(text) = token else {
            out.push(token);
            continue;
        };
        let is_delimiter = |token: &Token| match token {
            Token::Open(_) => opening,
            Token::Close(_) => !opening,
            Token::Text(_) | Token::Code(_) => false,
        };
        let count = out.iter().rev().take_while(|token| is_delimiter(token)).count();
        let flanked = out[out.len() - count..].iter().any(|token| match token {
            Token::Open(wrap) | Token::Close(wrap) => wrap.flanked(),
            Token::Text(_) | Token::Code(_) => false,
        });
        let kept = trim(&text);
        if !flanked || kept.len() == text.len() {
            out.push(Token::Text(text));
            continue;
        }
        changed = true;
        let delimiters = out.split_off(out.len() - count);
        let space = if opening { &text[..text.len() - kept.len()] } else { &text[kept.len()..] };
        out.push(Token::Text(space.to_owned()));
        out.extend(delimiters);
        if !kept.is_empty() {
            out.push(Token::Text(kept.to_owned()));
        }
    }
    (out, changed)
}

/// Inline Markdown for rich text. A mark stays open across runs that
/// share it, so each marked stretch is one pair of delimiters and the
/// pairs nest: `**a *b* c**`, not a pair per run.
pub(crate) fn inline(text: &InlineText) -> String {
    let spans: Vec<_> = text.spans().collect();
    let wraps: Vec<Vec<Wrap>> = spans.iter().map(|(_, run)| Wrap::of(&run.marks)).collect();
    // How many runs, from each run on, every one of its wraps lasts.
    let mut reach: Vec<Vec<usize>> = vec![Vec::new(); spans.len()];
    for at in (0..spans.len()).rev() {
        reach[at] = wraps[at]
            .iter()
            .map(|wrap| {
                let next = wraps.get(at + 1).and_then(|next| next.iter().position(|w| w == wrap));
                1 + next.map_or(0, |index| reach[at + 1][index])
            })
            .collect();
    }
    let mut tokens = Vec::new();
    let mut open: Vec<Wrap> = Vec::new();
    for (at, (span, run)) in spans.into_iter().enumerate() {
        let wanted = &wraps[at];
        // Keep the open wraps from the outermost in while the run
        // still has them; close the rest, innermost first.
        let keep = open.iter().take_while(|wrap| wanted.contains(wrap)).count();
        tokens.extend(open.drain(keep..).rev().map(Token::Close));
        // Open the rest so that the one that lasts longest is outermost
        // and closes last, which keeps stretches from being split.
        let mut new: Vec<usize> =
            (0..wanted.len()).filter(|&i| !open.contains(&wanted[i])).collect();
        new.sort_by_key(|&index| std::cmp::Reverse(reach[at][index]));
        for index in new {
            tokens.push(Token::Open(wanted[index].clone()));
            open.push(wanted[index].clone());
        }
        tokens.push(run_text(text, span, run));
    }
    tokens.extend(open.drain(..).rev().map(Token::Close));
    let tokens = flank(tokens);
    let mut out = String::new();
    for (token, underscore) in tokens.iter().zip(underscores(&tokens)) {
        match token {
            Token::Open(wrap) => wrap.open(underscore, &mut out),
            Token::Close(wrap) => wrap.close(underscore, &mut out),
            Token::Text(text) => out.push_str(text),
            // Each line is a span of its own, with the line break
            // between them, so no line starts with code text the
            // reader could take for a block marker.
            Token::Code(code) => {
                for (index, line) in code.split('\n').enumerate() {
                    if index > 0 {
                        out.push('\n');
                    }
                    if !line.is_empty() {
                        code_span(line, &mut out);
                    }
                }
            }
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
        kinds::PARAGRAPH if known => {
            // A blank line would be no paragraph at all. A line break is
            // written as a backslash at the end of the line. Line breaks
            // at the end, and whitespace after them, are dropped, as the
            // reader drops them, so that no backslash is left last.
            let line = if text.trim_ascii().is_empty() {
                EMPTY_PARAGRAPH.into()
            } else {
                let kept = text.trim_end();
                let text = if text[kept.len()..].contains('\n') { kept } else { &text };
                guard_start(text).replace('\n', "\\\n")
            };
            out.push_str(&format!("{pad}{line}\n\n"));
        }
        kinds::HEADING if known => {
            let level = int("level").unwrap_or(1).clamp(1, 3) as usize;
            out.push_str(&format!("{pad}{} {text}\n\n", "#".repeat(level)));
        }
        kinds::BULLETED if known => {
            // An item whose line would read as a divider (`- - -`)
            // has the first dash of its text escaped.
            let text = if is_divider(&format!("- {text}")) {
                text.replacen('-', "\\-", 1)
            } else {
                text.to_string()
            };
            out.push_str(&format!("{pad}- {text}\n"));
        }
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

/// The top-level blocks to write: all of them, less the empty
/// paragraph that normalization puts back at the end of a document
/// (as its only block, or after a block with no text), so that a
/// document is not written with an empty line it gets back anyway.
fn written_root(doc: &Document) -> &[BlockId] {
    let root = doc.root();
    let Some((last, rest)) = root.split_last() else {
        return root;
    };
    let repaired = doc.get(*last).is_some_and(|block| {
        block.kind.is(kinds::PARAGRAPH)
            && block.content.text().is_empty()
            && doc.children(Some(*last)).is_empty()
    }) && rest
        .last()
        .and_then(|id| doc.get(*id))
        .is_none_or(|before| !before.content.has_text());
    if repaired { rest } else { root }
}

/// Markdown for the document. Blocks with no Markdown form are
/// written as tagged fenced blocks so they survive a round trip.
pub fn to_markdown(doc: &Document) -> String {
    let mut out = String::new();
    write_blocks(doc, written_root(doc), 0, &mut out);
    let trimmed = out.trim_end().len();
    out.truncate(trimmed);
    out.push('\n');
    out
}
