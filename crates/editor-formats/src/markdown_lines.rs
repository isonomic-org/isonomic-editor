// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a Markdown line starts with: the block markers the reader
//! recognizes at the start of a line, shared with the writer so that it
//! can keep text from reading back as a marker.

use editor_model::kinds;

/// What follows `prefix` at the start of `body`, when it is followed by
/// a space or by nothing: a bare marker is an item with no text.
pub(crate) fn after_marker<'a>(body: &'a str, prefix: &str) -> Option<&'a str> {
    let rest = body.strip_prefix(prefix)?;
    if rest.is_empty() { Some(rest) } else { rest.strip_prefix(' ') }
}

/// A list line: its indent, its block type, a checkbox state and the
/// item text. A marker with nothing after it, as the writer leaves an
/// empty item at the end of a document, is an empty item.
pub(crate) fn list_item(line: &str) -> Option<(usize, &'static str, Option<bool>, &str)> {
    // Spaces and tabs are indent; a tab goes to the next multiple of 4.
    let body = line.trim_start_matches([' ', '\t']);
    let indent = line[..line.len() - body.len()]
        .bytes()
        .fold(0, |col, byte| if byte == b'\t' { col + 4 - col % 4 } else { col + 1 });
    let body = body.trim_end();
    for (prefix, checked) in [("- [ ]", false), ("- [x]", true), ("- [X]", true)] {
        if let Some(text) = after_marker(body, prefix) {
            return Some((indent, kinds::TODO, Some(checked), text));
        }
    }
    for bullet in ["-", "*", "+"] {
        if let Some(text) = after_marker(body, bullet) {
            return Some((indent, kinds::BULLETED, None, text));
        }
    }
    let digits = body.bytes().take_while(u8::is_ascii_digit).count();
    let text = after_marker(body.get(digits..)?, ".")?;
    (digits > 0 && digits < 10).then_some((indent, kinds::NUMBERED, None, text))
}

/// Whether a line, without the whitespace around it, is a divider:
/// three or more of one of `-`, `*` and `_`, with spaces or nothing
/// between them (`---`, `****`, `- - -`).
pub(crate) fn is_divider(trimmed: &str) -> bool {
    let mut marks = trimmed.chars().filter(|ch| *ch != ' ');
    let Some(first) = marks.next().filter(|ch| matches!(ch, '-' | '*' | '_')) else {
        return false;
    };
    let mut count = 1;
    for ch in marks {
        if ch != first {
            return false;
        }
        count += 1;
    }
    count >= 3
}

#[cfg(test)]
mod tests {
    use super::is_divider;

    #[test]
    fn dividers_are_runs_of_one_mark() {
        for line in ["---", "***", "___", "----", "****", "- - -", "* * *", "_  _ _", "-- -"] {
            assert!(is_divider(line), "{line:?}");
        }
        for line in ["", "-", "--", "- -", "-*-", "--a", "- - x", "-\t-\t-", "===", "+++"] {
            assert!(!is_divider(line), "{line:?}");
        }
    }
}
