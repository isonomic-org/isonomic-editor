// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The standard block set, as headless specs.
//!
//! A [`BlockSpec`] declares a block type: its schema and its entries
//! in the insert menu. How a block is drawn is the view crate's
//! concern and is not described here.

mod button;
mod manifest;
mod specs;
mod synced;
pub mod table;
mod tunes;

pub use button::button_entry;
pub use manifest::{
    API_LEVEL, DeclaredSpec, MANIFEST_FORMAT, MOST_MANIFEST_BYTES, ManifestError, read_manifest,
};
pub use specs::Specs;
pub use tunes::{ALIGN_TITLES, BACKGROUND_TITLES, standard_tunes};

/// The most types in a `ChildPolicy::Only` list (B27).
pub const MOST_ONLY_CHILDREN: usize = 64;
/// The most tunes in a `TunePolicy::Only` list a manifest gives (B27).
pub const MOST_ONLY_TUNES: usize = 64;
/// The most insert menu rows a type has (B27).
pub const MOST_MENU_ROWS: usize = 16;
/// The longest a menu title or keyword is, in bytes (B27).
pub const MOST_TITLE_BYTES: usize = 128;
/// The most keywords a menu row has.
pub const MOST_KEYWORDS: usize = 16;

use editor_model::{
    BlockSchema, ChildPolicy, ContentKind, Normalizer, PropDef, PropType, PropValue, Props,
    RegisterError, Registry, kinds,
};

/// One way to insert a block from a menu.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct MenuEntry {
    pub title: &'static str,
    pub keywords: &'static [&'static str],
    pub kind: &'static str,
    pub props: Props,
    /// The group the menu shows the row under, by its header. Empty
    /// for none: such a row is shown under [`OTHER_GROUP`].
    pub group: &'static str,
}

/// The insert menu's groups for the standard blocks, in the order an
/// empty query shows them.
pub const BASIC_GROUP: &str = "Basic blocks";
pub const ADVANCED_GROUP: &str = "Advanced blocks";
pub const MEDIA_GROUP: &str = "Media";
/// The group of the rows that insert an embed, one per engine the app
/// has (B50).
pub const EMBED_GROUP: &str = "Embeds";
/// The group of a row that names none.
pub const OTHER_GROUP: &str = "Other";

impl MenuEntry {
    /// A row titled `title`, found also by `keywords`, that inserts a
    /// block of `kind` with no properties.
    pub fn new(title: &'static str, keywords: &'static [&'static str], kind: &'static str) -> Self {
        Self { title, keywords, kind, props: Props::new(), group: "" }
    }

    /// Shows the row under the header `group`.
    pub fn group(mut self, group: &'static str) -> Self {
        self.group = group;
        self
    }

    /// The header the menu shows the row under: its group, or
    /// [`OTHER_GROUP`] when it names none.
    pub fn header(&self) -> &'static str {
        if self.group.is_empty() { OTHER_GROUP } else { self.group }
    }

    /// The properties the inserted block starts with.
    pub fn props(mut self, props: Props) -> Self {
        self.props = props;
        self
    }
}

/// A block type.
pub trait BlockSpec: Send + Sync + 'static {
    fn name(&self) -> &'static str;
    fn schema(&self) -> BlockSchema;
    fn menu(&self) -> Vec<MenuEntry> {
        Vec::new()
    }

    /// The type's readable forms (B25): Markdown for people, HTML and
    /// plain text. None keeps the default ones.
    fn forms(&self) -> Option<std::sync::Arc<dyn editor_formats::Forms>> {
        None
    }

    /// Clears, in the properties of a pasted or duplicated block of
    /// this type, what must not exist twice (B25). Pure. It gets the
    /// properties as stored, maybe of an earlier version (`$version`);
    /// the editor's own `$` keys stay the original's, and a copy it takes
    /// past a limit goes in unchanged. The default changes nothing.
    fn duplicate(&self, _props: &mut Props) {}

    /// Typed prefixes that turn a paragraph into this type (B24), at
    /// most [`editor_commands::MOST_RULES`]. Each must name this type
    /// and take a prefix no standard rule and no other rule has.
    fn rules(&self) -> Vec<editor_commands::InputRule> {
        Vec::new()
    }

    /// The properties of a block written under version `from` of this
    /// type, as the current version reads them (B28). Pure,
    /// deterministic and total; it leaves keys of a later version as
    /// they are. It must not panic: a panic is caught, and the block
    /// read as stored, only in builds that unwind. The default changes
    /// nothing.
    fn migrate(&self, _from: u32, props: Props) -> Props {
        props
    }
}

struct Standard {
    name: &'static str,
    content: ContentKind,
    children: ChildPolicy,
    props: Vec<PropDef>,
    menu: Vec<MenuEntry>,
}

impl BlockSpec for Standard {
    fn name(&self) -> &'static str {
        self.name
    }

    fn schema(&self) -> BlockSchema {
        let mut schema = BlockSchema::new(self.name, self.content, self.children.clone());
        schema.props = self.props.clone();
        schema
    }

    fn menu(&self) -> Vec<MenuEntry> {
        self.menu.clone()
    }
}

fn entry(title: &'static str, keywords: &'static [&'static str], kind: &'static str) -> MenuEntry {
    MenuEntry::new(title, keywords, kind).group(group_of(kind))
}

/// The group a standard block's rows are shown under.
fn group_of(kind: &str) -> &'static str {
    match kind {
        kinds::IMAGE | kinds::FILE | kinds::BOOKMARK => MEDIA_GROUP,
        kinds::CODE
        | kinds::CALLOUT
        | kinds::TOGGLE
        | kinds::TABLE
        | kinds::TABLE_OF_CONTENTS
        | kinds::EQUATION => ADVANCED_GROUP,
        _ => BASIC_GROUP,
    }
}

fn spec(
    name: &'static str,
    content: ContentKind,
    children: ChildPolicy,
    menu: Vec<MenuEntry>,
) -> Standard {
    Standard { name, content, children, props: Vec::new(), menu }
}

/// The icon a new callout shows.
pub const CALLOUT_ICON: &str = "\u{1F4A1}";

/// The tune that colors a block's background, any block's: one of
/// [`BACKGROUNDS`]. A name a view does not know draws no background.
pub const BACKGROUND_TUNE: &str = "background";

/// The background colors the block menu offers, by the name the
/// document keeps, in the order it shows them.
pub const BACKGROUNDS: [&str; 6] = ["red", "yellow", "green", "blue", "magenta", "cyan"];

/// The tune that places the rows of a block's text in its width: one
/// of [`ALIGNMENTS`]. Without it, or with a name a view does not know,
/// rows begin at the start edge. Start and end follow the direction the
/// text reads in.
pub const ALIGN_TUNE: &str = "align";

/// The alignments the block menu offers, by the name the document
/// keeps, in the order it shows them. `start` is the same as none.
pub const ALIGNMENTS: [&str; 4] = ["start", "center", "end", "justify"];

/// The tier 2 blocks built so far: callout, toggle (a toggle heading
/// is a toggle with a level of 1 to 3) and table of contents.
fn tier_two() -> Vec<Standard> {
    use ChildPolicy::{Any, None as NoChildren};
    let mut callout = spec(
        kinds::CALLOUT,
        ContentKind::Inline,
        Any,
        vec![entry("Callout", &["callout", "note", "tip", "aside"], kinds::CALLOUT)],
    );
    callout.props =
        vec![PropDef::new("icon", PropType::Text, PropValue::Text(CALLOUT_ICON.to_owned()))];
    let toggle = |level: i64, title: &'static str| {
        entry(title, &["toggle", "collapse", "fold", "details"], kinds::TOGGLE)
            .props(Props::from([("level".to_owned(), PropValue::Int(level))]))
    };
    let mut toggles = spec(
        kinds::TOGGLE,
        ContentKind::Inline,
        Any,
        vec![
            toggle(0, "Toggle list"),
            toggle(1, "Toggle heading 1"),
            toggle(2, "Toggle heading 2"),
            toggle(3, "Toggle heading 3"),
        ],
    );
    toggles.props = vec![PropDef::new("level", PropType::Int, PropValue::Int(0))];
    let contents = spec(
        kinds::TABLE_OF_CONTENTS,
        ContentKind::None,
        NoChildren,
        vec![entry("Table of contents", &["toc", "contents", "outline"], kinds::TABLE_OF_CONTENTS)],
    );
    let equation = spec(
        kinds::EQUATION,
        ContentKind::Plain,
        ChildPolicy::None,
        vec![entry("Equation", &["equation", "math", "formula", "tex", "latex"], kinds::EQUATION)],
    );
    let [list, column] = columns_specs();
    vec![
        callout,
        toggles,
        contents,
        media(kinds::IMAGE),
        media(kinds::FILE),
        bookmark(),
        equation,
        embed(),
        button::button(),
        synced::synced(),
        list,
        column,
    ]
}

/// The properties of a column block.
pub mod columns {
    /// The column's share of the list's width, from 0 to 1. Zero, or
    /// none, takes an even share; the view scales the shares to fill
    /// the width.
    pub const WIDTH: &str = "width";
    /// The most columns side by side in one list.
    pub const MOST_COLUMNS: usize = 6;
    /// The narrowest share a column is given when widths are set.
    pub const LEAST_SHARE: f64 = 0.1;
}

/// A column list, which holds columns only, and a column, which holds
/// any blocks. Neither has text. A list is made by dragging a block
/// beside another (`editor_commands::move_beside`), not from the menu.
fn columns_specs() -> [Standard; 2] {
    use editor_model::PropRule;
    let only = ChildPolicy::Only(vec![editor_model::BlockKind::new(kinds::COLUMN)]);
    let list = spec(kinds::COLUMN_LIST, ContentKind::None, only, Vec::new());
    let width = PropDef::new(columns::WIDTH, PropType::Float, PropValue::Float(0.0))
        .rule(PropRule::Range { min: 0.0, max: 1.0 });
    let mut column = spec(kinds::COLUMN, ContentKind::None, ChildPolicy::Any, Vec::new());
    column.props = vec![width];
    [list, column]
}

/// The properties of an image or file block (B29). A block without a
/// reference is empty: being uploaded, failed, or waiting to be chosen.
pub mod media {
    /// What the host issued for the file, which only it can read.
    pub const REFERENCE: &str = "reference";
    /// The file's name, as it came in.
    pub const NAME: &str = "name";
    pub const MIME: &str = "mime";
    /// The size in bytes.
    pub const BYTES: &str = "bytes";
    /// An image's size in pixels; zero when not known.
    pub const WIDTH: &str = "width";
    pub const HEIGHT: &str = "height";
    /// The longest reference a host may issue (B27).
    pub const MOST_REFERENCE_BYTES: usize = 2048;
}

/// The properties of a bookmark block (B29): the address, and what the
/// host's preview of it said, settled once when the block was made.
pub mod bookmark {
    pub const URL: &str = "url";
    pub const TITLE: &str = "title";
    pub const DESCRIPTION: &str = "description";
    pub const SITE: &str = "site";
    /// A reference to an image, as an image block holds one.
    pub const IMAGE: &str = "image";
    /// The address the preview is for. A preview whose address is no
    /// longer the block's is not shown, and the new one is asked for.
    pub const PREVIEWED: &str = "previewed";
    /// The longest title, description and site name kept (B27).
    pub const MOST_TITLE_BYTES: usize = 512;
    pub const MOST_DESCRIPTION_BYTES: usize = 2048;
}

/// A bookmark block: no text, no children, an address and its preview.
fn bookmark() -> Standard {
    use editor_model::PropRule;
    let text = |name, most| {
        PropDef::new(name, PropType::Text, PropValue::Text(String::new()))
            .rule(PropRule::MaxBytes(most))
    };
    let props = vec![
        text(bookmark::URL, 2048),
        text(bookmark::TITLE, bookmark::MOST_TITLE_BYTES),
        text(bookmark::DESCRIPTION, bookmark::MOST_DESCRIPTION_BYTES),
        text(bookmark::SITE, bookmark::MOST_TITLE_BYTES),
        text(bookmark::IMAGE, media::MOST_REFERENCE_BYTES),
        text(bookmark::PREVIEWED, 2048),
    ];
    let entry = entry("Bookmark", &["bookmark", "link", "preview", "embed"], kinds::BOOKMARK);
    let mut spec = spec(kinds::BOOKMARK, ContentKind::None, ChildPolicy::None, vec![entry]);
    spec.props = props;
    spec
}

/// An embed block: no text, no children, what [`editor_model::embed`]
/// says. It has no menu row of its own: a view offers a row per engine
/// it can draw.
fn embed() -> Standard {
    use editor_model::{PropRule, embed};
    let text = |name, most| {
        PropDef::new(name, PropType::Text, PropValue::Text(String::new()))
            .rule(PropRule::MaxBytes(most))
    };
    let rows = PropDef::new(embed::HEIGHT, PropType::Int, PropValue::Int(0))
        .rule(PropRule::Range { min: 0.0, max: f64::from(embed::MOST_ROWS) });
    let mut spec = spec(kinds::EMBED, ContentKind::None, ChildPolicy::None, Vec::new());
    spec.props = vec![
        text(embed::ENGINE, embed::MOST_ENGINE_BYTES),
        text(embed::REFERENCE, embed::MOST_REFERENCE_BYTES),
        text(embed::TITLE, embed::MOST_TITLE_BYTES),
        text(embed::FALLBACK, embed::MOST_FALLBACK_BYTES),
        rows,
    ];
    spec
}

/// An image or file block: no text, no children, the facts of B29.
fn media(kind: &'static str) -> Standard {
    use editor_model::PropRule;
    let text = |name| PropDef::new(name, PropType::Text, PropValue::Text(String::new()));
    let count = |name| {
        PropDef::new(name, PropType::Int, PropValue::Int(0))
            .rule(PropRule::Range { min: 0.0, max: i64::MAX as f64 })
    };
    let reference = text(media::REFERENCE).rule(PropRule::MaxBytes(media::MOST_REFERENCE_BYTES));
    let mut props = vec![reference, text(media::NAME), text(media::MIME), count(media::BYTES)];
    let entry = match kind {
        kinds::IMAGE => {
            props.extend([count(media::WIDTH), count(media::HEIGHT)]);
            entry("Image", &["image", "picture", "photo"], kinds::IMAGE)
        }
        _ => entry("File", &["file", "attachment", "upload"], kinds::FILE),
    };
    let mut spec = spec(kind, ContentKind::None, ChildPolicy::None, vec![entry]);
    spec.props = props;
    spec
}

/// The standard blocks: tier 1 (paragraph, headings, lists, to-do,
/// quote, divider and code) and the tier 2 blocks built so far, the
/// table among them.
pub fn standard() -> Vec<Box<dyn BlockSpec>> {
    use ChildPolicy::{Any, None as NoChildren};
    use ContentKind::{Inline, Plain};
    let heading = |level: i64, title: &'static str| {
        entry(title, &["heading", "title", "h"], kinds::HEADING)
            .props(Props::from([("level".to_owned(), PropValue::Int(level))]))
    };
    let mut headings = spec(
        kinds::HEADING,
        Inline,
        NoChildren,
        vec![heading(1, "Heading 1"), heading(2, "Heading 2"), heading(3, "Heading 3")],
    );
    headings.props = vec![PropDef::new("level", PropType::Int, PropValue::Int(1))];
    let mut todo = spec(
        kinds::TODO,
        Inline,
        Any,
        vec![entry("To-do", &["todo", "task", "check"], kinds::TODO)],
    );
    todo.props = vec![PropDef::new("checked", PropType::Bool, PropValue::Bool(false))];
    let mut code = spec(
        kinds::CODE,
        Plain,
        NoChildren,
        vec![entry("Code", &["code", "snippet"], kinds::CODE)],
    );
    code.props = vec![PropDef::new("language", PropType::Text, PropValue::Text(String::new()))];
    let specs = vec![
        spec(
            kinds::PARAGRAPH,
            Inline,
            Any,
            vec![entry("Text", &["paragraph", "plain"], kinds::PARAGRAPH)],
        ),
        headings,
        spec(
            kinds::BULLETED,
            Inline,
            Any,
            vec![entry("Bulleted list", &["bullet", "ul"], kinds::BULLETED)],
        ),
        spec(
            kinds::NUMBERED,
            Inline,
            Any,
            vec![entry("Numbered list", &["number", "ol"], kinds::NUMBERED)],
        ),
        todo,
        spec(kinds::QUOTE, Inline, Any, vec![entry("Quote", &["quote", "cite"], kinds::QUOTE)]),
        spec(
            kinds::DIVIDER,
            ContentKind::None,
            NoChildren,
            vec![entry("Divider", &["divider", "rule", "line"], kinds::DIVIDER)],
        ),
        code,
    ];
    let mut specs: Vec<Box<dyn BlockSpec>> = specs
        .into_iter()
        .chain(tier_two())
        .map(|spec| Box::new(spec) as Box<dyn BlockSpec>)
        .collect();
    // Before the table of contents, so that "table" finds it first.
    let contents = specs.iter().position(|spec| spec.name() == kinds::TABLE_OF_CONTENTS);
    specs.insert(contents.unwrap_or(specs.len()), Box::new(table::TableSpec));
    specs
}

/// A registry holding the given specs, or the first fault in them.
pub fn try_registry_of(specs: &[Box<dyn BlockSpec>]) -> Result<Registry, RegisterError> {
    let mut registry = Registry::new();
    for spec in specs {
        registry.register(spec.schema())?;
    }
    tunes::register_standard_tunes(&mut registry);
    Ok(registry)
}

/// A registry holding the given specs. A spec the registry refuses
/// (see [`Registry::register`]) is left out; [`try_registry_of`] names
/// it. The standard set registers whole.
pub fn registry_of(specs: &[Box<dyn BlockSpec>]) -> Registry {
    let mut registry = Registry::new();
    for spec in specs {
        // Refused, it changes nothing: the spec is left out.
        let _ = registry.register(spec.schema());
    }
    tunes::register_standard_tunes(&mut registry);
    registry
}

/// A registry holding the standard blocks.
pub fn standard_registry() -> Registry {
    registry_of(&standard())
}

/// Menu entries that match what was typed after the trigger, together
/// under their headers: the groups in the order of their best entry,
/// and in each group best first: title prefixes, then keyword
/// prefixes, then substrings.
pub fn search_menu(specs: &[Box<dyn BlockSpec>], query: &str) -> Vec<MenuEntry> {
    search_rows(specs.iter().flat_map(|spec| spec.menu()), query)
}

/// [`search_menu`] over `entries`.
fn search_rows(entries: impl Iterator<Item = MenuEntry>, query: &str) -> Vec<MenuEntry> {
    let query = query.trim().to_lowercase();
    let mut ranked: Vec<(u8, usize, MenuEntry)> = Vec::new();
    for (order, entry) in entries.enumerate() {
        let title = entry.title.to_lowercase();
        let rank = if query.is_empty() || title.starts_with(&query) {
            0
        } else if entry.keywords.iter().any(|word| word.starts_with(&query)) {
            1
        } else if title.contains(&query) {
            2
        } else {
            continue;
        };
        ranked.push((rank, order, entry));
    }
    ranked.sort_by_key(|(rank, order, _)| (*rank, *order));
    // Rows stay together under their headers: groups in the order of
    // their best row, rows in a group best first.
    let mut groups: Vec<&'static str> = Vec::new();
    for (_, _, entry) in &ranked {
        if !groups.contains(&entry.header()) {
            groups.push(entry.header());
        }
    }
    ranked.sort_by_key(|(_, _, entry)| groups.iter().position(|group| *group == entry.header()));
    ranked.into_iter().map(|(_, _, entry)| entry).collect()
}

/// The normalization pass, in the shape a store takes.
pub fn normalizer() -> Normalizer {
    Box::new(editor_commands::normalize)
}
