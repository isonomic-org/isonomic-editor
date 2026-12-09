// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Whitespace next to the delimiters of a mark, moved outside them so
//! that what is written reads back as the same mark.

use crate::markdown::{Token, Wrap};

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
pub(crate) fn flank(mut tokens: Vec<Token>) -> Vec<Token> {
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
