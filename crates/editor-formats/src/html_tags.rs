// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the HTML reader makes of each element: its role, the marks it
//! sets and a code block's language.

use editor_model::{DEFAULT_HIGHLIGHT, Mark, Marks};

use crate::html_in::{Notes, Role};
use crate::html_lex::{decode, style_value};
use crate::sanitize::{attribute, safe_link};

/// The marks an element's name and style give, on top of `outer`.
pub(crate) fn marks_of(name: &str, inside: &str, outer: &Marks, notes: &mut Notes) -> Marks {
    let mut marks = outer.clone();
    match name {
        "b" | "strong" => marks.bold = true,
        "i" | "em" | "cite" | "dfn" | "var" => marks.italic = true,
        "u" | "ins" => marks.underline = true,
        "s" | "strike" | "del" => marks.strike = true,
        "code" | "kbd" | "samp" | "tt" => marks.code = true,
        "mark" => marks.set(&Mark::Highlight(DEFAULT_HIGHLIGHT.into())),
        "a" => match attribute(inside, "href").map(|href| decode(href.trim())) {
            Some(href) if safe_link(&href) && !href.chars().any(char::is_control) => {
                marks.set(&Mark::Link(href));
            }
            Some(href) if !href.is_empty() => notes.note("link"),
            _ => {}
        },
        _ => {}
    }
    let Some(style) = attribute(inside, "style") else { return marks };
    let style = decode(style);
    if let Some(weight) = style_value(&style, "font-weight") {
        match weight.as_str() {
            "bold" | "bolder" | "600" | "700" | "800" | "900" => marks.bold = true,
            "normal" | "lighter" | "100" | "200" | "300" | "400" | "500" => marks.bold = false,
            _ => {}
        }
    }
    if let Some(slant) = style_value(&style, "font-style") {
        marks.italic = matches!(slant.as_str(), "italic" | "oblique");
    }
    for property in ["text-decoration", "text-decoration-line"] {
        if let Some(line) = style_value(&style, property) {
            marks.underline |= line.contains("underline");
            marks.strike |= line.contains("line-through");
        }
    }
    marks
}

/// What an element is to the reader; `None` for one it does not know.
pub(crate) fn role_of(name: &str) -> Option<Role> {
    Some(match name {
        "p" | "div" | "section" | "article" | "header" | "footer" | "main" | "aside" | "nav"
        | "figure" | "figcaption" | "address" | "dl" | "dt" | "dd" | "center" | "details"
        | "summary" | "body" | "html" | "form" | "fieldset" | "legend" | "hgroup" | "search"
        | "caption" => Role::Soft,
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "pre" | "listing" | "ul" | "ol" | "menu"
        | "dir" => Role::Hard,
        "li" | "blockquote" => Role::Holder,
        "table" => Role::Table,
        "a" | "b" | "strong" | "i" | "em" | "cite" | "dfn" | "var" | "u" | "ins" | "s"
        | "strike" | "del" | "code" | "kbd" | "samp" | "tt" | "mark" | "span" | "font"
        | "small" | "big" | "sub" | "sup" | "abbr" | "acronym" | "q" | "bdi" | "bdo" | "label"
        | "time" | "data" | "nobr" | "wbr" | "ruby" | "rt" | "rp" | "output" | "meter"
        | "progress" | "picture" | "source" | "track" | "area" | "map" | "audio" | "video"
        | "canvas" | "meta" | "link" | "base" | "col" | "colgroup" | "thead" | "tbody"
        | "tfoot" | "tr" | "td" | "th" | "input" | "option" | "optgroup" | "datalist" | "img"
        | "br" | "hr" => Role::Inline,
        _ => return None,
    })
}

/// A code block's language from its `class`: `language-rust` or
/// `lang-rust`, letters, digits and `+#._-` only, at most 32 bytes.
pub(crate) fn language(inside: &str) -> Option<String> {
    let class = decode(attribute(inside, "class")?);
    class.split_ascii_whitespace().find_map(|name| {
        let lang = name.strip_prefix("language-").or_else(|| name.strip_prefix("lang-"))?;
        let fine = !lang.is_empty()
            && lang.len() <= 32
            && lang.bytes().all(|b| b.is_ascii_alphanumeric() || b"+#._-".contains(&b));
        fine.then(|| lang.to_owned())
    })
}
