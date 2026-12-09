// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Declared blocks (B30): a block type given as data, a manifest, read
//! from its text into a [`BlockSpec`]. The reader is given the text and
//! opens nothing. It is total: a damaged manifest, one over a limit, or
//! one at a higher [`API_LEVEL`] than this editor's is refused with the
//! fault named, never a panic.
//!
//! A manifest is one JSON object:
//!
//! ```json
//! {
//!   "manifest": 1,
//!   "api_level": 1,
//!   "type": "acme.poll",
//!   "version": 1,
//!   "content": "inline",
//!   "children": "none",
//!   "enter": "paragraph",
//!   "props": [
//!     { "name": "question", "type": "text", "default": "", "rule": { "max_bytes": 200 } }
//!   ],
//!   "menu": [ { "title": "Poll", "keywords": ["vote"], "props": {} } ],
//!   "markdown": "fence"
//! }
//! ```
//!
//! `content` is `inline`, `plain` or `none`; `children` is `any`, `none`
//! or a list of type names; `enter` is `same_kind`, `paragraph` or
//! `line_break` (optional); a rule is `{ "range": [min, max] }`,
//! `{ "max_bytes": n }`, `{ "one_of": [...] }` or
//! `{ "items": { "type": t, "max": n } }`; `markdown` is `fence`, the
//! lossless form, or `text`, which writes the block's text in readable
//! Markdown. `version`, `enter`, `props`, `menu` and `markdown` may be
//! left out. Unknown fields are refused at every level, so a manifest
//! for a later reader is not read wrongly; a key given twice counts
//! with its last value, as JSON readers commonly take it.

use std::collections::HashSet;
use std::fmt;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use editor_model::{
    BlockKind, BlockRef, BlockSchema, ChildPolicy, ContentKind, Enter, PropDef, PropRule, PropType,
    PropValue, Props, RegisterError, Registry,
};
use serde_json::Value;

use crate::{BlockSpec, MenuEntry};

/// The level of what a declared block can use. It goes up with each
/// addition; a manifest that needs more is refused.
pub const API_LEVEL: u32 = 1;

/// The manifest format this reader reads.
pub const MANIFEST_FORMAT: u64 = 1;

/// The most bytes a manifest's text holds.
pub const MOST_MANIFEST_BYTES: usize = 64 * 1024;

/// The deepest a manifest's JSON nests.
const MOST_MANIFEST_LEVELS: usize = 16;

/// Why a manifest was refused.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum ManifestError {
    /// Not one JSON object, or nested too deeply.
    Syntax(String),
    /// A field is missing, of the wrong kind, or holds a value this
    /// reader does not know.
    Field(String),
    /// Past a limit: the text's size, or one of B27.
    Limit(String),
    /// A manifest format this reader does not read.
    Format { needs: u64, has: u64 },
    /// An API level higher than this editor's.
    Level { needs: u64, has: u64 },
    /// The type the manifest declares is refused (B23).
    Register(RegisterError),
}

impl fmt::Display for ManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax(why) => write!(f, "not a manifest: {why}"),
            Self::Field(field) => write!(f, "the field {field:?} is missing or wrong"),
            Self::Limit(what) => write!(f, "past a limit: {what}"),
            Self::Format { needs, has } => {
                write!(f, "needs manifest format {needs}, this reader reads {has}")
            }
            Self::Level { needs, has } => {
                write!(f, "needs API level {needs}, this editor has {has}")
            }
            Self::Register(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for ManifestError {}

/// A block type read from a manifest.
#[derive(Clone, Debug)]
pub struct DeclaredSpec {
    schema: BlockSchema,
    menu: Vec<MenuEntry>,
    name: &'static str,
    readable_text: bool,
}

impl BlockSpec for DeclaredSpec {
    fn name(&self) -> &'static str {
        self.name
    }

    fn schema(&self) -> BlockSchema {
        self.schema.clone()
    }

    fn menu(&self) -> Vec<MenuEntry> {
        self.menu.clone()
    }

    fn forms(&self) -> Option<Arc<dyn editor_formats::Forms>> {
        self.readable_text.then(|| Arc::new(TextForm) as Arc<dyn editor_formats::Forms>)
    }
}

/// The readable form `"markdown": "text"` asks for: the block's text.
struct TextForm;

impl editor_formats::Forms for TextForm {
    fn markdown(&self, block: BlockRef<'_>) -> Option<String> {
        let text = block.block().content.text();
        (!text.trim().is_empty()).then(|| text.to_owned())
    }
}

/// Reads a manifest's text into a block type, or names the first fault.
/// The type is checked as registration checks it, so a spec that reads
/// registers.
///
/// The strings a spec hands out for the life of the program (its name,
/// its menu's titles and keywords) are kept for that long: a manifest is
/// read once, at start-up, and its text is at most
/// [`MOST_MANIFEST_BYTES`].
pub fn read_manifest(text: &str) -> Result<DeclaredSpec, ManifestError> {
    if text.len() > MOST_MANIFEST_BYTES {
        return Err(ManifestError::Limit("manifest size".into()));
    }
    if editor_formats::json_nesting(text) > MOST_MANIFEST_LEVELS {
        return Err(ManifestError::Syntax("nested too deeply".into()));
    }
    let value: Value =
        serde_json::from_str(text).map_err(|error| ManifestError::Syntax(error.to_string()))?;
    let object = value.as_object().ok_or_else(|| ManifestError::Syntax("not an object".into()))?;
    let field = |name: &str| ManifestError::Field(name.to_owned());
    let format = object.get("manifest").and_then(Value::as_u64).ok_or_else(|| field("manifest"))?;
    if format == 0 {
        return Err(field("manifest"));
    }
    if format > MANIFEST_FORMAT {
        return Err(ManifestError::Format { needs: format, has: MANIFEST_FORMAT });
    }
    let level =
        object.get("api_level").and_then(Value::as_u64).ok_or_else(|| field("api_level"))?;
    if level == 0 {
        return Err(field("api_level"));
    }
    if level > u64::from(API_LEVEL) {
        return Err(ManifestError::Level { needs: level, has: u64::from(API_LEVEL) });
    }
    const KNOWN: [&str; 10] = [
        "manifest",
        "api_level",
        "type",
        "version",
        "content",
        "children",
        "enter",
        "props",
        "menu",
        "markdown",
    ];
    if let Some(unknown) = object.keys().find(|key| !KNOWN.contains(&key.as_str())) {
        return Err(field(unknown));
    }
    let kind = object.get("type").and_then(Value::as_str).ok_or_else(|| field("type"))?;
    let content = match object.get("content").and_then(Value::as_str) {
        Some("inline") => ContentKind::Inline,
        Some("plain") => ContentKind::Plain,
        Some("none") => ContentKind::None,
        _ => return Err(field("content")),
    };
    let children = match object.get("children") {
        Some(Value::String(any)) if any == "any" => ChildPolicy::Any,
        Some(Value::String(none)) if none == "none" => ChildPolicy::None,
        Some(Value::Array(kinds)) => {
            if kinds.len() > crate::MOST_ONLY_CHILDREN {
                return Err(ManifestError::Limit("children".into()));
            }
            let kinds = strings(kinds).ok_or_else(|| field("children"))?;
            let named = |kind: &String| {
                editor_model::names::is_standard_name(kind)
                    || editor_model::names::is_app_name(kind)
            };
            let repeated = kinds.iter().enumerate().any(|(at, kind)| kinds[..at].contains(kind));
            if !kinds.iter().all(named) || repeated {
                return Err(field("children"));
            }
            ChildPolicy::Only(kinds.iter().map(|kind| BlockKind::new(kind)).collect())
        }
        _ => return Err(field("children")),
    };
    let mut schema = BlockSchema::new(kind, content, children);
    if let Some(version) = object.get("version") {
        schema.version =
            version.as_u64().and_then(|v| u32::try_from(v).ok()).ok_or_else(|| field("version"))?;
    }
    if let Some(enter) = object.get("enter") {
        schema.enter = match enter.as_str() {
            Some("same_kind") => Enter::SameKind,
            Some("paragraph") => Enter::Paragraph,
            Some("line_break") => Enter::LineBreak,
            _ => return Err(field("enter")),
        };
    }
    let props = match object.get("props") {
        None => &[][..],
        Some(props) => props.as_array().ok_or_else(|| field("props"))?.as_slice(),
    };
    for prop in props {
        schema.props.push(prop_def(prop)?);
    }
    // Checked as registration checks it: an app's name, the version,
    // the properties.
    if !editor_model::names::is_app_name(kind) {
        return Err(ManifestError::Register(RegisterError::Name(kind.to_owned())));
    }
    Registry::new().register(schema.clone()).map_err(ManifestError::Register)?;
    let rows = match object.get("menu") {
        None => Vec::new(),
        Some(Value::Array(rows)) => {
            if rows.len() > crate::MOST_MENU_ROWS {
                return Err(ManifestError::Limit("menu".into()));
            }
            rows.iter().map(|row| menu_row(row, &schema)).collect::<Result<_, _>>()?
        }
        Some(_) => return Err(field("menu")),
    };
    let readable_text = match object.get("markdown").map(Value::as_str) {
        None | Some(Some("fence")) => false,
        Some(Some("text")) if content != ContentKind::None => true,
        _ => return Err(field("markdown")),
    };
    // Only a manifest that reads whole keeps its strings.
    let name = keep(kind);
    let menu = rows.into_iter().map(|row| row.entry(name)).collect();
    Ok(DeclaredSpec { schema, menu, name, readable_text })
}

fn strings(values: &[Value]) -> Option<Vec<String>> {
    values.iter().map(|value| value.as_str().map(str::to_owned)).collect()
}

fn prop_type(value: Option<&Value>) -> Option<PropType> {
    Some(match value?.as_str()? {
        "bool" => PropType::Bool,
        "int" => PropType::Int,
        "float" => PropType::Float,
        "text" => PropType::Text,
        "list" => PropType::List,
        "map" => PropType::Map,
        "any" => PropType::Any,
        _ => return None,
    })
}

/// The first key of `object` that is not one of `known`.
fn unknown<'a>(object: &'a Value, known: &[&str]) -> Option<&'a str> {
    let object = object.as_object()?;
    object.keys().map(String::as_str).find(|key| !known.contains(key))
}

fn prop_def(prop: &Value) -> Result<PropDef, ManifestError> {
    let field = |name: &str| ManifestError::Field(format!("props.{name}"));
    if let Some(key) = unknown(prop, &["name", "type", "default", "rule"]) {
        return Err(field(key));
    }
    let name = prop.get("name").and_then(Value::as_str).ok_or_else(|| field("name"))?;
    let ty = prop_type(prop.get("type")).ok_or_else(|| field("type"))?;
    let default = prop.get("default").ok_or_else(|| field("default"))?;
    let default: PropValue =
        serde_json::from_value(default.clone()).map_err(|_| field("default"))?;
    let mut def = PropDef::new(name, ty, PropValue::Null);
    if let Some(rule) = prop.get("rule") {
        def = def.rule(prop_rule(rule).ok_or_else(|| field("rule"))?);
    }
    def.default = as_declared(&def, default);
    Ok(def)
}

/// `value` as `def` declares it: JSON writes a whole number the same
/// with or without a decimal point, so for a `float`, or a list of
/// them, a whole number is the float of that value.
fn as_declared(def: &PropDef, value: PropValue) -> PropValue {
    let float = |value: PropValue| match value {
        PropValue::Int(n) => PropValue::Float(n as f64),
        other => other,
    };
    match (def.ty, &def.rule, value) {
        (PropType::Float, _, value) => float(value),
        (_, Some(PropRule::Items { ty: PropType::Float, .. }), PropValue::List(items)) => {
            PropValue::List(items.into_iter().map(float).collect())
        }
        (_, _, value) => value,
    }
}

fn prop_rule(rule: &Value) -> Option<PropRule> {
    let object = rule.as_object().filter(|object| object.len() == 1)?;
    let (kind, value) = object.iter().next()?;
    Some(match kind.as_str() {
        "range" => {
            let [min, max] = value.as_array()?.as_slice() else { return None };
            let (min, max) = (min.as_f64()?, max.as_f64()?);
            (min <= max).then_some(PropRule::Range { min, max })?
        }
        "max_bytes" => PropRule::MaxBytes(usize::try_from(value.as_u64()?).ok()?),
        "one_of" => PropRule::OneOf(strings(value.as_array()?)?),
        "items" => {
            if unknown(value, &["type", "max"]).is_some() {
                return None;
            }
            let ty = prop_type(value.get("type"))?;
            let max = usize::try_from(value.get("max")?.as_u64()?).ok()?;
            PropRule::Items { ty, max }
        }
        _ => return None,
    })
}

/// Keeps `text` for the life of the program, once: a string kept
/// before is handed out again, so reading the same manifest again keeps
/// nothing new.
fn keep(text: &str) -> &'static str {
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
struct MenuRow {
    title: String,
    keywords: Vec<String>,
    props: Props,
}

impl MenuRow {
    fn entry(self, kind: &'static str) -> MenuEntry {
        let keywords: Vec<&'static str> = self.keywords.iter().map(|word| keep(word)).collect();
        let keywords = keep_list(&keywords);
        MenuEntry { title: keep(&self.title), keywords, kind, props: self.props }
    }
}

fn menu_row(row: &Value, schema: &BlockSchema) -> Result<MenuRow, ManifestError> {
    let field = |name: &str| ManifestError::Field(format!("menu.{name}"));
    if let Some(key) = unknown(row, &["title", "keywords", "props"]) {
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
    Ok(MenuRow { title: title.to_owned(), keywords, props })
}
