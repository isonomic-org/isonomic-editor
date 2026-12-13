// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Splitting HTML into tags and text for the HTML reader. Total and
//! linear: any input splits, and each byte is looked at a bounded
//! number of times. Comments, declarations and processing instructions
//! are left out; an element whose content is never text, such as a
//! script, is left out with all it holds.

use crate::sanitize::tag_end;

/// Elements left out with everything inside them.
pub(crate) const DROPPED_WITH_CONTENT: &[&str] = &[
    "script", "style", "iframe", "object", "embed", "template", "noscript", "textarea", "title",
    "head", "svg", "math", "select", "button", "frameset", "noembed", "noframes",
];

/// A piece of HTML.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Token<'a> {
    /// An opening tag: its name in lowercase and what follows the name
    /// up to the `>`, attributes included.
    Open { name: String, inside: &'a str },
    /// A closing tag's name, in lowercase.
    Close(String),
    /// Text between tags, entities not yet decoded.
    Text(&'a str),
    /// An element left out with its content, by name.
    Dropped(String),
}

/// The tokens of `source`, in order.
pub(crate) struct Lexer<'a> {
    source: &'a str,
    at: usize,
}

impl<'a> Lexer<'a> {
    pub(crate) fn new(source: &'a str) -> Self {
        Self { source, at: 0 }
    }

    /// The index just past the closing tag of `name` from `from` on,
    /// matched in any case; the end of the input when there is none.
    fn past_close(&self, name: &str, from: usize) -> usize {
        let bytes = self.source.as_bytes();
        let mut at = from;
        while let Some(found) = self.source[at..].find("</") {
            let start = at + found + 2;
            let end = start + name.len();
            let matches = bytes
                .get(start..end)
                .is_some_and(|candidate| candidate.eq_ignore_ascii_case(name.as_bytes()));
            let ends_name = bytes.get(end).is_none_or(|b| !b.is_ascii_alphanumeric());
            if matches && ends_name {
                return self.source[end..].find('>').map_or(self.source.len(), |gt| end + gt + 1);
            }
            at = start;
        }
        self.source.len()
    }
}

/// A tag's name: ASCII letters and digits up to whitespace, `/` or the
/// end, in lowercase; empty when it holds anything else.
fn name_of(inside: &str) -> String {
    let name = inside
        .trim_start_matches('/')
        .split(|c: char| c.is_ascii_whitespace() || c == '/')
        .next()
        .unwrap_or("");
    if name.chars().all(|c| c.is_ascii_alphanumeric()) {
        name.to_ascii_lowercase()
    } else {
        String::new()
    }
}

impl<'a> Iterator for Lexer<'a> {
    type Item = Token<'a>;

    fn next(&mut self) -> Option<Token<'a>> {
        let source = self.source;
        loop {
            if self.at >= source.len() {
                return None;
            }
            let rest = &source[self.at..];
            let Some(lt) = rest.find('<') else {
                self.at = source.len();
                return Some(Token::Text(rest));
            };
            if lt > 0 {
                self.at += lt;
                return Some(Token::Text(&rest[..lt]));
            }
            let starts_tag = rest[1..]
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic() || matches!(c, '/' | '!' | '?'));
            if !starts_tag {
                // A `<` before anything else is text.
                self.at += 1;
                return Some(Token::Text("<"));
            }
            if let Some(body) = rest.strip_prefix("<!--") {
                // A comment, to its end or to the end of the input;
                // `<!-->` and `<!--->` end at once.
                let skip = if body.starts_with('>') {
                    1
                } else if body.starts_with("->") {
                    2
                } else {
                    body.find("-->").map_or(body.len(), |end| end + 3)
                };
                self.at += 4 + skip;
                continue;
            }
            let Some(end) = tag_end(source, self.at + 1) else {
                // A `<` that opens no tag: the rest is text.
                self.at = source.len();
                return Some(Token::Text(rest));
            };
            let inside = &source[self.at + 1..end];
            self.at = end + 1;
            if inside.starts_with('!') || inside.starts_with('?') {
                continue;
            }
            let name = name_of(inside);
            if inside.starts_with('/') {
                return Some(Token::Close(name));
            }
            if DROPPED_WITH_CONTENT.contains(&name.as_str()) {
                if !inside.trim_end().ends_with('/') {
                    self.at = self.past_close(&name, self.at);
                }
                return Some(Token::Dropped(name));
            }
            let inside = &inside[inside.len().min(name.len())..];
            return Some(Token::Open { name, inside });
        }
    }
}

/// Named entities read; any other is kept as written.
const ENTITIES: &[(&str, char)] = &[
    ("amp", '&'),
    ("lt", '<'),
    ("gt", '>'),
    ("quot", '"'),
    ("apos", '\''),
    ("nbsp", '\u{a0}'),
    ("ensp", '\u{2002}'),
    ("emsp", '\u{2003}'),
    ("thinsp", '\u{2009}'),
    ("shy", '\u{ad}'),
    ("copy", '©'),
    ("reg", '®'),
    ("trade", '™'),
    ("hellip", '…'),
    ("mdash", '—'),
    ("ndash", '–'),
    ("lsquo", '‘'),
    ("rsquo", '’'),
    ("ldquo", '“'),
    ("rdquo", '”'),
    ("laquo", '«'),
    ("raquo", '»'),
    ("bull", '•'),
    ("middot", '·'),
    ("times", '×'),
    ("divide", '÷'),
    ("deg", '°'),
    ("euro", '€'),
    ("pound", '£'),
    ("yen", '¥'),
    ("cent", '¢'),
    ("sect", '§'),
    ("para", '¶'),
    ("larr", '←'),
    ("rarr", '→'),
    ("uarr", '↑'),
    ("darr", '↓'),
];

/// The character a numeric entity's body (after `#`) names; U+FFFD for
/// one that names no character, or NUL.
fn numeric(body: &str) -> Option<char> {
    let value = match body.strip_prefix(['x', 'X']) {
        Some(hex) => u32::from_str_radix(hex, 16),
        None => body.parse::<u32>(),
    };
    let value = value.unwrap_or(u32::MAX);
    if body.trim_start_matches(['x', 'X']).is_empty() {
        return None;
    }
    Some(char::from_u32(value).filter(|ch| *ch != '\0').unwrap_or('\u{fffd}'))
}

/// `text` with its entities decoded. An `&` that starts no entity read
/// here is kept as written.
pub(crate) fn decode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        rest = &rest[amp + 1..];
        let body: &str = {
            let len = rest
                .bytes()
                .take(32)
                .take_while(|b| b.is_ascii_alphanumeric() || *b == b'#')
                .count();
            &rest[..len]
        };
        let named = || ENTITIES.iter().find(|(name, _)| *name == body).map(|(_, ch)| *ch);
        let ch = match body.strip_prefix('#') {
            Some(number) => numeric(number),
            None => named(),
        };
        match ch {
            Some(ch) if rest[body.len()..].starts_with(';') => {
                out.push(ch);
                rest = &rest[body.len() + 1..];
            }
            _ => out.push('&'),
        }
    }
    out.push_str(rest);
    out
}

/// The value of `property` in a `style` attribute, lowercased and
/// trimmed: `font-weight` in `color: red; FONT-WEIGHT: 700` is `700`.
pub(crate) fn style_value(style: &str, property: &str) -> Option<String> {
    style.split(';').find_map(|declaration| {
        let (key, value) = declaration.split_once(':')?;
        key.trim().eq_ignore_ascii_case(property).then(|| value.trim().to_ascii_lowercase())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens(source: &str) -> Vec<Token<'_>> {
        Lexer::new(source).collect()
    }

    #[test]
    fn splits_tags_and_text() {
        assert_eq!(
            tokens("a<B class=x>b</b><!-- c --><!doctype html>"),
            vec![
                Token::Text("a"),
                Token::Open { name: "b".into(), inside: " class=x" },
                Token::Text("b"),
                Token::Close("b".into()),
            ]
        );
    }

    #[test]
    fn leaves_out_scripts_with_what_they_hold() {
        let read = tokens("a<script>x</p><b>y</SCRIPT >b<style/>c");
        assert_eq!(
            read,
            vec![
                Token::Text("a"),
                Token::Dropped("script".into()),
                Token::Text("b"),
                Token::Dropped("style".into()),
                Token::Text("c"),
            ]
        );
        assert_eq!(tokens("<script>never closed").len(), 1);
    }

    #[test]
    fn a_lone_lt_is_text() {
        assert_eq!(tokens("1 < 2"), vec![Token::Text("1 "), Token::Text("<"), Token::Text(" 2")]);
        assert_eq!(tokens("a <b"), vec![Token::Text("a "), Token::Text("<b")]);
    }

    #[test]
    fn decodes_entities() {
        assert_eq!(decode("&lt;a&gt; &amp;amp; &#65;&#x42; &bogus; & &#0; &#xD800;"), {
            "<a> &amp; AB &bogus; & \u{fffd} \u{fffd}"
        });
        assert_eq!(decode("&#;&#x;"), "&#;&#x;");
    }

    #[test]
    fn reads_style_values() {
        assert_eq!(style_value("color: red; FONT-WEIGHT : 700", "font-weight").unwrap(), "700");
        assert_eq!(style_value("color", "color"), None);
    }
}
