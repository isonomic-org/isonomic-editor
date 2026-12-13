// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A manifest's insert menu rows, and the strings a spec keeps for the
//! life of the program.

use std::collections::HashSet;
use std::sync::{Mutex, OnceLock, PoisonError};

use editor_model::{BlockSchema, PropValue, Props};
use serde_json::Value;

use super::{ManifestError, as_declared, strings, unknown};
use crate::MenuEntry;

/// Keeps `text` for the life of the program, once: a string kept
/// before is handed out again, so reading the same manifest again keeps
/// nothing new.
pub(super) fn keep(text: &str) -> &'static str {
    static KEPT: OnceLock<Mutex<HashSet<&'static str>>> = OnceLock::new();
    let mut kept = KEPT.get_or_init(Mutex::default).lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(known) = kept.get(text) {
        return known;
    }
    let new: &'static str = Box::leak(text.to_owned().into_boxed_str());
    kept.insert(new);
    new
}

/// Keeps a list of kept strings for the life of the program, once.
fn keep_list(words: &[&'static str]) -> &'static [&'static str] {
    static KEPT: OnceLock<Mutex<HashSet<&'static [&'static str]>>> = OnceLock::new();
    let mut kept = KEPT.get_or_init(Mutex::default).lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(known) = kept.get(words) {
        return known;
    }
    let new: &'static [&'static str] = Box::leak(words.to_vec().into_boxed_slice());
    kept.insert(new);
    new
}

/// A menu row as read, before its strings are kept.
pub(super) struct MenuRow {
    title: String,
    keywords: Vec<String>,
    props: Props,
    group: Option<String>,
}

impl MenuRow {
    pub(super) fn entry(self, kind: &'static str) -> MenuEntry {
        let keywords: Vec<&'static str> = self.keywords.iter().map(|word| keep(word)).collect();
        let keywords = keep_list(&keywords);
        let group = self.group.as_deref().map_or("", keep);
        MenuEntry::new(keep(&self.title), keywords, kind).props(self.props).group(group)
    }
}

/// One menu row. `groups` is whether the manifest's level lets a row
/// name its group.
pub(super) fn menu_row(
    row: &Value,
    schema: &BlockSchema,
    groups: bool,
) -> Result<MenuRow, ManifestError> {
    let field = |name: &str| ManifestError::Field(format!("menu.{name}"));
    if let Some(key) = unknown(row, &["title", "keywords", "props", "group"]) {
        return Err(field(key));
    }
    let title = row.get("title").and_then(Value::as_str).ok_or_else(|| field("title"))?;
    if title.is_empty() || title.len() > crate::MOST_TITLE_BYTES {
        return Err(ManifestError::Limit("menu title".into()));
    }
    let keywords = match row.get("keywords") {
        None => Vec::new(),
        Some(Value::Array(words)) => strings(words).ok_or_else(|| field("keywords"))?,
        Some(_) => return Err(field("keywords")),
    };
    if keywords.len() > crate::MOST_KEYWORDS
        || keywords.iter().any(|w| w.len() > crate::MOST_TITLE_BYTES)
    {
        return Err(ManifestError::Limit("menu keywords".into()));
    }
    let group = match row.get("group") {
        None => None,
        Some(_) if !groups => return Err(field("group")),
        Some(Value::String(group))
            if !group.is_empty() && group.len() <= crate::MOST_TITLE_BYTES =>
        {
            Some(group.clone())
        }
        Some(Value::String(_)) => return Err(ManifestError::Limit("menu group".into())),
        Some(_) => return Err(field("group")),
    };
    let props: Props = match row.get("props") {
        None => Props::new(),
        Some(props) => serde_json::from_value(props.clone()).map_err(|_| field("props"))?,
    };
    // An insert row sets only declared properties, to values that fit.
    let fits = |(key, value): (&String, &PropValue)| {
        schema.props.iter().any(|def| def.name == *key && def.fits(value))
    };
    let declared = |(key, value): (String, PropValue)| {
        let def = schema.props.iter().find(|def| def.name == key);
        let value = match def {
            Some(def) => as_declared(def, value),
            None => value,
        };
        (key, value)
    };
    let props: Props = props.into_iter().map(declared).collect();
    if !props.iter().all(fits) {
        return Err(field("props"));
    }
    Ok(MenuRow { title: title.to_owned(), keywords, props, group })
}
