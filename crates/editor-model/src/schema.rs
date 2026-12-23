// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashMap;

use crate::{Block, BlockKind, PropValue, kinds, names};

/// What kind of text a block carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ContentKind {
    /// Rich text: marks and inline atoms.
    Inline,
    /// Unformatted text, as in a code block.
    Plain,
    /// No text of its own.
    None,
    /// A table: rows, columns and the text of its cells, and no text of
    /// its own (B32).
    Table,
}

/// Which children a block may hold.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ChildPolicy {
    None,
    Any,
    Only(Vec<BlockKind>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PropType {
    Bool,
    Int,
    Float,
    Text,
    List,
    Map,
    Any,
}

/// What a declared property's value must also satisfy, past its type.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum PropRule {
    /// An `Int` or `Float` from `min` to `max`, both included.
    Range { min: f64, max: f64 },
    /// `Text` of at most this many bytes.
    MaxBytes(usize),
    /// `Text` that is one of these.
    OneOf(Vec<String>),
    /// A `List` of at most `max` items, each of type `ty`.
    Items { ty: PropType, max: usize },
}

/// One declared property: its name, type, default and rule.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct PropDef {
    pub name: String,
    pub ty: PropType,
    pub default: PropValue,
    pub rule: Option<PropRule>,
}

impl PropDef {
    pub fn new(name: &str, ty: PropType, default: PropValue) -> Self {
        Self { name: name.to_owned(), ty, default, rule: None }
    }

    pub fn rule(mut self, rule: PropRule) -> Self {
        self.rule = Some(rule);
        self
    }

    /// Whether `value` has the declared type and passes the rule. A
    /// range is exact for whole numbers within ±2^53.
    pub fn fits(&self, value: &PropValue) -> bool {
        has_type(self.ty, value)
            && match (&self.rule, value) {
                (None, _) => true,
                (Some(PropRule::Range { min, max }), PropValue::Int(n)) => {
                    (*min..=*max).contains(&(*n as f64))
                }
                (Some(PropRule::Range { min, max }), PropValue::Float(n)) => {
                    (*min..=*max).contains(n)
                }
                (Some(PropRule::MaxBytes(most)), PropValue::Text(text)) => text.len() <= *most,
                (Some(PropRule::OneOf(choices)), PropValue::Text(text)) => choices.contains(text),
                (Some(PropRule::Items { ty, max }), PropValue::List(items)) => {
                    items.len() <= *max && items.iter().all(|item| has_type(*ty, item))
                }
                // A rule for another type than the value's never passes.
                (Some(_), _) => false,
            }
    }
}

/// Whether `value` is of type `ty`.
pub fn has_type(ty: PropType, value: &PropValue) -> bool {
    matches!(
        (ty, value),
        (PropType::Any, _)
            | (PropType::Bool, PropValue::Bool(_))
            | (PropType::Int, PropValue::Int(_))
            | (PropType::Float, PropValue::Float(_))
            | (PropType::Text, PropValue::Text(_))
            | (PropType::List, PropValue::List(_))
            | (PropType::Map, PropValue::Map(_))
    )
}

/// Why a block type was not registered.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum RegisterError {
    /// The type's name is neither a standard nor an app's name.
    Name(String),
    /// A type of that name is registered already.
    Twice(String),
    /// A property's name is not one segment, or starts with `$`.
    PropName { kind: String, prop: String },
    /// A property is declared twice.
    PropTwice { kind: String, prop: String },
    /// A property's default does not fit its own definition.
    Default { kind: String, prop: String },
    /// The schema's version is 0; versions start at 1.
    Version(String),
    /// More properties than [`MOST_DECLARED_PROPS`].
    TooManyProps(String),
    /// A menu entry of the type's spec inserts another type.
    Menu(String),
    /// An input rule of the type's spec turns text into another type,
    /// has an empty or overlong prefix, takes a prefix a standard rule
    /// or another rule has, or is one of more than 16.
    Rule(String),
    /// A tune misnamed, registered twice, with a default or a choice
    /// that does not fit it, or one more than [`crate::MOST_TUNES`].
    Tune(String),
    /// An app's type declares table content, which only the standard
    /// set's `table` holds (B32).
    Content(String),
}

impl std::fmt::Display for RegisterError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Name(kind) => write!(f, "{kind:?} is not a block type name"),
            Self::Twice(kind) => write!(f, "{kind:?} is registered twice"),
            Self::PropName { kind, prop } => write!(f, "{kind}: {prop:?} is not a property name"),
            Self::PropTwice { kind, prop } => write!(f, "{kind}: {prop:?} is declared twice"),
            Self::Default { kind, prop } => {
                write!(f, "{kind}: the default of {prop:?} does not fit")
            }
            Self::Version(kind) => write!(f, "{kind}: versions start at 1"),
            Self::TooManyProps(kind) => {
                write!(f, "{kind}: more than {MOST_DECLARED_PROPS} properties")
            }
            Self::Menu(kind) => write!(f, "{kind}: a menu entry inserts another type"),
            Self::Rule(kind) => write!(f, "{kind}: an input rule is refused"),
            Self::Tune(name) => write!(f, "the tune {name:?} is refused"),
            Self::Content(kind) => write!(f, "{kind}: only a standard type holds a table"),
        }
    }
}

impl std::error::Error for RegisterError {}

/// The most properties a type declares (B27).
pub const MOST_DECLARED_PROPS: usize = 64;

/// What Enter does in a block of a type, with the caret inside its
/// text (B24). In an empty block of a type that splits, Enter leaves
/// its container instead, and then makes it a paragraph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Enter {
    /// Splits it into a block of the same type with no properties set,
    /// which read as their defaults, as list items do.
    SameKind,
    /// Splits it, continuing with a paragraph.
    Paragraph,
    /// Puts a line break in its text, as code does. A type whose text
    /// is plain always does this, whatever it declares.
    LineBreak,
}

impl Enter {
    /// What Enter does in a type of this name and content unless it
    /// declares otherwise: a line break in plain text, the same type in
    /// the standard list items, a paragraph after anything else.
    pub fn default_for(kind: &str, content: ContentKind) -> Self {
        use crate::kinds::{BULLETED, NUMBERED, TODO};
        match content {
            ContentKind::Plain => Self::LineBreak,
            _ if [BULLETED, NUMBERED, TODO].contains(&kind) => Self::SameKind,
            _ => Self::Paragraph,
        }
    }
}

/// A block type, as data.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct BlockSchema {
    pub kind: BlockKind,
    pub content: ContentKind,
    pub children: ChildPolicy,
    pub props: Vec<PropDef>,
    pub version: u32,
    /// What Enter does inside its text: [`Enter::default_for`] unless
    /// set with [`BlockSchema::enter`].
    pub enter: Enter,
    /// Which registered tunes it takes; all unless set with
    /// [`BlockSchema::tunes`].
    pub tunes: crate::TunePolicy,
}

impl BlockSchema {
    pub fn new(kind: &str, content: ContentKind, children: ChildPolicy) -> Self {
        let enter = Enter::default_for(kind, content);
        let (props, tunes) = (Vec::new(), crate::TunePolicy::All);
        Self { kind: BlockKind::new(kind), content, children, props, version: 1, enter, tunes }
    }

    /// The type's version (B28), from 1. Raise it only when an older
    /// app must not edit the block.
    pub fn version(mut self, version: u32) -> Self {
        self.version = version;
        self
    }

    /// Declares which registered tunes the type takes.
    pub fn tunes(mut self, tunes: crate::TunePolicy) -> Self {
        self.tunes = tunes;
        self
    }

    /// Declares what Enter does inside the type's text.
    pub fn enter(mut self, enter: Enter) -> Self {
        self.enter = enter;
        self
    }

    pub fn prop(mut self, def: PropDef) -> Self {
        self.props.push(def);
        self
    }
}

/// The known block types. A block of a type missing from the registry
/// is kept intact, holds its text as rich text, and accepts any child;
/// the editor treats it as a block without text (see
/// [`Registry::edits_text`]).
#[derive(Clone, Debug, Default)]
pub struct Registry {
    blocks: HashMap<BlockKind, BlockSchema>,
    pub(crate) migrations: HashMap<BlockKind, crate::Migrate>,
    pub(crate) tunes: Vec<crate::TuneDef>,
    pub(crate) duplicates: HashMap<BlockKind, crate::Duplicate>,
}

impl Registry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes a block type out: its blocks are then of a type the registry
    /// does not know, kept as they are.
    #[doc(hidden)]
    pub fn unregister(&mut self, kind: &str) {
        self.blocks.remove(&BlockKind::new(kind));
    }

    /// Registers a block type, after checking it: its name is a
    /// standard or an app's name (`crate::names`), not registered yet;
    /// its version is at least 1; it declares at most
    /// [`MOST_DECLARED_PROPS`] properties, each named by one segment,
    /// once, with a default that fits; an app's type does not hold a
    /// table ([`ContentKind::Table`]). A type refused changes nothing.
    pub fn register(&mut self, schema: BlockSchema) -> Result<(), RegisterError> {
        let kind = schema.kind.as_str().to_owned();
        if !names::is_standard_name(&kind) && !names::is_app_name(&kind) {
            return Err(RegisterError::Name(kind));
        }
        if schema.content == ContentKind::Table && !names::is_standard_name(&kind) {
            return Err(RegisterError::Content(kind));
        }
        if self.blocks.contains_key(&schema.kind) {
            return Err(RegisterError::Twice(kind));
        }
        if schema.version == 0 {
            return Err(RegisterError::Version(kind));
        }
        if schema.props.len() > MOST_DECLARED_PROPS {
            return Err(RegisterError::TooManyProps(kind));
        }
        for (at, def) in schema.props.iter().enumerate() {
            let prop = def.name.clone();
            if !names::is_segment(&def.name) {
                return Err(RegisterError::PropName { kind, prop });
            }
            if schema.props[..at].iter().any(|earlier| earlier.name == def.name) {
                return Err(RegisterError::PropTwice { kind, prop });
            }
            if !def.fits(&def.default) {
                return Err(RegisterError::Default { kind, prop });
            }
        }
        self.blocks.insert(schema.kind.clone(), schema);
        Ok(())
    }

    pub fn get(&self, kind: &BlockKind) -> Option<&BlockSchema> {
        self.blocks.get(kind)
    }

    pub fn is_known(&self, kind: &BlockKind) -> bool {
        self.blocks.contains_key(kind)
    }

    /// How a block of `kind` holds its text. A type nobody registered
    /// holds rich text, so its text, marks and atoms are kept as they
    /// came; that says how it is stored, not that it may be edited.
    /// Whether the editor edits a block's text is
    /// [`Registry::edits_text`].
    pub fn content(&self, kind: &BlockKind) -> ContentKind {
        self.get(kind).map_or(ContentKind::Inline, |schema| schema.content)
    }

    /// What Enter does in a block of `kind`: the type's declaration,
    /// a line break for plain text, a paragraph for a type nobody
    /// registered.
    pub fn enter(&self, kind: &BlockKind) -> Enter {
        match self.get(kind) {
            Some(schema) if schema.content == ContentKind::Plain => Enter::LineBreak,
            Some(schema) => schema.enter,
            None => Enter::Paragraph,
        }
    }

    /// Whether the editor edits this block's text: its type is
    /// registered and holds text. A block of a type nobody registered
    /// keeps its text, but the editor does not know what it means, so
    /// to every command and to the view it is a block without text.
    pub fn edits_text(&self, block: &Block) -> bool {
        block.content.has_text() && self.is_known(&block.kind)
    }

    pub fn allows_child(&self, parent: &BlockKind, child: &BlockKind) -> bool {
        match self.get(parent).map(|schema| &schema.children) {
            None | Some(ChildPolicy::Any) => true,
            Some(ChildPolicy::None) => false,
            Some(ChildPolicy::Only(allowed)) => allowed.contains(child),
        }
    }

    /// The declared default for a property, if the type declares it.
    pub fn default_prop(&self, kind: &BlockKind, name: &str) -> Option<&PropValue> {
        let schema = self.get(kind)?;
        schema.props.iter().find(|def| def.name == name).map(|def| &def.default)
    }

    /// The type new empty text blocks take.
    pub fn default_kind(&self) -> BlockKind {
        BlockKind::new(kinds::PARAGRAPH)
    }
}
