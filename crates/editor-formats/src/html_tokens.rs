// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A small, tolerant HTML tokenizer. It never fails: a tag cut off by
//! the end of the input is dropped, and a `<` that opens no tag is
//! text.

/// Elements whose content is raw text, skipped with the element.
const RAW: [&str; 6] = ["script", "style", "title", "textarea", "xmp", "noscript"];

/// One piece of HTML.
#[derive(Debug, PartialEq)]
pub(crate) enum Token<'a> {
    /// Text, with entities still encoded.
    Text(&'a str),
    /// A start tag: lowercase name, raw attributes, and whether it
    /// was written self-closing.
    Start { name: String, attrs: Vec<(String, &'a str)>, closed: bool },
    /// An end tag's lowercase name.
    End(String),
}

impl Token<'_> {
    /// An attribute's decoded value, if the tag has it.
    pub(crate) fn attr(&self, key: &str) -> Option<String> {
        let Token::Start { attrs, .. } = self else { return None };
        let (_, raw) = attrs.iter().find(|(name, _)| name == key)?;
        let mut out = String::new();
        decode(raw, &mut out);
        Some(out)
    }
}

pub(crate) struct Tokens<'a> {
    src: &'a str,
    at: usize,
}

impl<'a> Tokens<'a> {
    pub(crate) fn new(src: &'a str) -> Self {
        Self { src, at: 0 }
    }

    fn byte(&self, at: usize) -> Option<u8> {
        self.src.as_bytes().get(at).copied()
    }

    /// Moves past the next `needle`, or to the end.
    fn skip_past(&mut self, needle: &str) {
        self.at = match self.src.get(self.at..).and_then(|rest| rest.find(needle)) {
            Some(found) => self.at + found + needle.len(),
            None => self.src.len(),
        };
    }

    /// Moves past the end tag of a raw-text element, or to the end.
    fn skip_raw(&mut self, name: &str) {
        let bytes = self.src.as_bytes();
        while let Some(found) = self.src.get(self.at..).and_then(|rest| rest.find("</")) {
            let start = self.at + found + 2;
            let end = start + name.len();
            let matches =
                bytes.get(start..end).is_some_and(|got| got.eq_ignore_ascii_case(name.as_bytes()));
            let bounded = !bytes.get(end).is_some_and(u8::is_ascii_alphanumeric);
            self.at = start;
            if matches && bounded {
                self.skip_past(">");
                return;
            }
        }
        self.at = self.src.len();
    }

    /// Reads a name made of anything but space, `/`, `>` and `=`.
    fn name(&mut self) -> &'a str {
        let start = self.at;
        while let Some(b) = self.byte(self.at) {
            if b.is_ascii_whitespace() || matches!(b, b'/' | b'>' | b'=') {
                break;
            }
            self.at += 1;
        }
        // The stop bytes are ASCII, so `start..at` lies on boundaries.
        self.src.get(start..self.at).unwrap_or_default()
    }

    fn skip_space(&mut self) {
        while self.byte(self.at).is_some_and(|b| b.is_ascii_whitespace()) {
            self.at += 1;
        }
    }

    /// An attribute value after `=`. `None` when the input ends inside
    /// a quoted value.
    fn value(&mut self) -> Option<&'a str> {
        self.skip_space();
        match self.byte(self.at) {
            Some(quote @ (b'"' | b'\'')) => {
                let start = self.at + 1;
                let len = self.src.get(start..)?.find(quote as char)?;
                self.at = start + len + 1;
                self.src.get(start..start + len)
            }
            _ => {
                let start = self.at;
                while self.byte(self.at).is_some_and(|b| !b.is_ascii_whitespace() && b != b'>') {
                    self.at += 1;
                }
                self.src.get(start..self.at)
            }
        }
    }

    /// A tag after its `<` or `</`. `None` when the input ends first.
    fn tag(&mut self, end: bool) -> Option<Token<'a>> {
        let name = self.name().to_ascii_lowercase();
        let mut attrs = Vec::new();
        let mut closed = false;
        loop {
            self.skip_space();
            match self.byte(self.at)? {
                b'>' => {
                    self.at += 1;
                    break;
                }
                b'/' => {
                    self.at += 1;
                    closed = self.byte(self.at) == Some(b'>');
                }
                _ => {
                    let key = self.name().to_ascii_lowercase();
                    if key.is_empty() {
                        // A stray `=`: step over it.
                        self.at += 1;
                        continue;
                    }
                    self.skip_space();
                    let mut raw = "";
                    if self.byte(self.at) == Some(b'=') {
                        self.at += 1;
                        raw = self.value()?;
                    }
                    attrs.push((key, raw));
                }
            }
        }
        if end {
            return Some(Token::End(name));
        }
        if RAW.contains(&name.as_str()) && !closed {
            self.skip_raw(&name);
            return Some(Token::Text(""));
        }
        Some(Token::Start { name, attrs, closed })
    }
}

impl<'a> Iterator for Tokens<'a> {
    type Item = Token<'a>;

    fn next(&mut self) -> Option<Token<'a>> {
        loop {
            let rest = self.src.get(self.at..)?;
            if rest.is_empty() {
                return None;
            }
            if !rest.starts_with('<') {
                let len = rest.find('<').unwrap_or(rest.len());
                self.at += len;
                return Some(Token::Text(&rest[..len]));
            }
            let after = self.byte(self.at + 1);
            if rest.starts_with("<!--") {
                self.at += 4;
                self.skip_past("-->");
            } else if matches!(after, Some(b'!' | b'?')) {
                self.skip_past(">");
            } else if after.is_some_and(|b| b.is_ascii_alphabetic()) {
                self.at += 1;
                return match self.tag(false) {
                    Some(token) => Some(token),
                    None => {
                        self.at = self.src.len();
                        None
                    }
                };
            } else if after == Some(b'/')
                && self.byte(self.at + 2).is_some_and(|b| b.is_ascii_alphabetic())
            {
                self.at += 2;
                let token = self.tag(true);
                if token.is_none() {
                    self.at = self.src.len();
                }
                return token;
            } else {
                self.at += 1;
                return Some(Token::Text("<"));
            }
        }
    }
}

fn named(name: &str) -> Option<char> {
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{a0}',
        "copy" => '\u{a9}',
        "reg" => '\u{ae}',
        "trade" => '\u{2122}',
        "hellip" => '\u{2026}',
        "mdash" => '\u{2014}',
        "ndash" => '\u{2013}',
        "lsquo" => '\u{2018}',
        "rsquo" => '\u{2019}',
        "ldquo" => '\u{201c}',
        "rdquo" => '\u{201d}',
        "laquo" => '\u{ab}',
        "raquo" => '\u{bb}',
        "middot" => '\u{b7}',
        "bull" => '\u{2022}',
        "times" => '\u{d7}',
        "deg" => '\u{b0}',
        "euro" => '\u{20ac}',
        _ => return None,
    })
}

/// A character reference after `&#`: the character and the bytes read.
/// A reference to no valid character reads as U+FFFD.
fn numeric(rest: &str) -> Option<(char, usize)> {
    let (radix, skip) = match rest.as_bytes().first() {
        Some(b'x' | b'X') => (16, 1),
        _ => (10, 0),
    };
    let digits = rest[skip..].bytes().take_while(|b| (*b as char).is_digit(radix)).count();
    if digits == 0 {
        return None;
    }
    let value = rest[skip..skip + digits]
        .chars()
        .try_fold(0u32, |acc, ch| acc.checked_mul(radix)?.checked_add(ch.to_digit(radix)?));
    let ch = value.filter(|v| *v != 0).and_then(char::from_u32).unwrap_or('\u{fffd}');
    let semi = usize::from(rest[skip + digits..].starts_with(';'));
    Some((ch, skip + digits + semi))
}

/// Appends `text` to `out` with character references decoded. An
/// unknown or malformed reference is kept as written.
pub(crate) fn decode(text: &str, out: &mut String) {
    let mut rest = text;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        rest = &rest[amp + 1..];
        if let Some(body) = rest.strip_prefix('#')
            && let Some((ch, len)) = numeric(body)
        {
            out.push(ch);
            rest = &body[len..];
            continue;
        }
        let len = rest.bytes().take(32).take_while(u8::is_ascii_alphanumeric).count();
        if rest[len..].starts_with(';')
            && let Some(ch) = named(&rest[..len])
        {
            out.push(ch);
            rest = &rest[len + 1..];
            continue;
        }
        out.push('&');
    }
    out.push_str(rest);
}
