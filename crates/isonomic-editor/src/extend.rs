// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! An app's own block types (docs/spec/extension.md). Part of the
//! stable surface: from 1.0 it only grows, with defaulted trait methods
//! and new constructors and setters (B28).
//!
//! A type without text can have a view of its own (B24): it draws the
//! block with the theme's tokens and edits it only through the
//! block's handle, behind a guard that falls back to the unknown-block
//! row when the view panics or is too slow (B27).
//!
//! ```
//! use isonomic_editor::extend::*;
//! use isonomic_editor::ui::{
//!     AnyElement, App, InteractiveElement as _, IntoElement as _, ParentElement as _,
//!     StatefulInteractiveElement as _, Window, div,
//! };
//!
//! struct Poll;
//!
//! impl BlockSpec for Poll {
//!     fn name(&self) -> &'static str {
//!         "acme.poll"
//!     }
//!     fn schema(&self) -> BlockSchema {
//!         BlockSchema::new("acme.poll", ContentKind::Inline, ChildPolicy::None)
//!     }
//!     fn menu(&self) -> Vec<MenuEntry> {
//!         vec![MenuEntry::new("Poll", &["vote"], "acme.poll")]
//!     }
//! }
//!
//! struct Likes;
//!
//! impl BlockSpec for Likes {
//!     fn name(&self) -> &'static str {
//!         "acme.likes"
//!     }
//!     fn schema(&self) -> BlockSchema {
//!         let count = PropDef::new("count", PropType::Int, PropValue::Int(0));
//!         BlockSchema::new("acme.likes", ContentKind::None, ChildPolicy::None).prop(count)
//!     }
//! }
//!
//! struct LikesView;
//!
//! impl BlockView for LikesView {
//!     fn render(&self, block: &BlockCx<'_>, _: &mut Window, _: &mut App) -> AnyElement {
//!         let count = block.prop("count").and_then(PropValue::as_int).unwrap_or(0);
//!         let handle = block.handle();
//!         div()
//!             .id("like")
//!             .child(format!("{count} likes"))
//!             .on_click(move |_, _, cx| {
//!                 handle.set_prop(cx, "count", count + 1);
//!             })
//!             .into_any_element()
//!     }
//! }
//!
//! let extensions = Extensions::new()
//!     .block(Poll)
//!     .block_with_view(Likes, LikesView)
//!     .build()
//!     .expect("a sound set");
//! # let _ = extensions;
//! ```

use std::fmt;
use std::rc::Rc;
use std::sync::Arc;

pub use crate::command::CommandArgs;
use editor_blocks::Specs;
pub use editor_blocks::{
    ADVANCED_GROUP, API_LEVEL, BASIC_GROUP, BlockSpec, DeclaredSpec, EMBED_GROUP, MANIFEST_FORMAT,
    MEDIA_GROUP, MOST_KEYWORDS, MOST_MANIFEST_BYTES, MOST_MENU_ROWS, MOST_ONLY_CHILDREN,
    MOST_ONLY_TUNES, MOST_TITLE_BYTES, ManifestError, MenuEntry, OTHER_GROUP, read_manifest,
};
use editor_commands::Commands;
pub use editor_commands::{
    BlockCommand, CommandCx, CommandError, Edit, MOST_ARGS_BYTES, MOST_ARGS_DEPTH, MOST_COMMANDS,
};
pub use editor_formats::{Forms, MOST_FORM_BYTES, sanitize_html};
pub use editor_gpui::Preset;
use editor_gpui::extend::{AppKeys, BlockViews, KeySpec, embed_entry, embed_view};
pub use editor_gpui::extend::{
    BlockCx, BlockHandle, BlockSelection, BlockView, Calendar, Clock, EmbedCx, EmbedHandle,
    EmbedView, Fault, FaultKind, FixedCalendar, Frame, InputRule, KeyError, MOST_KEYS,
    MOST_MENU_ITEMS, MOST_PREFIX_BYTES, MOST_RULES, ManualClock, MenuItem, RENDER_BUDGET,
    RENDER_STRIKE, STRIKES_TO_SUSPEND, SystemCalendar, SystemClock,
};
use editor_gpui::host::{Host, Hosted};
pub use editor_model::{
    BlockKind, BlockRef, BlockSchema, ChildPolicy, ContentKind, Enter, MOST_TUNES, PropDef,
    PropRule, PropType, PropValue, Props, RegisterError, TuneChoice, TuneDef, TunePolicy,
};

/// The block types an app adds to the standard set, with their views,
/// checked once and shared by every editor given it through
/// [`crate::Options::extensions`]. Cheap to clone; it never changes.
/// Not `Send`, as views are not.
#[derive(Clone, Debug)]
pub struct Extensions {
    pub(crate) specs: Specs,
    pub(crate) views: BlockViews,
    pub(crate) host: Option<Hosted>,
    pub(crate) commands: Commands,
    pub(crate) keys: AppKeys,
}

/// Two sets are equal when they are the same set, built once and
/// cloned.
impl PartialEq for Extensions {
    fn eq(&self, other: &Self) -> bool {
        self.specs.same(&other.specs)
    }
}

impl Eq for Extensions {}

/// Collects an app's block types for [`Extensions`].
#[derive(Default)]
pub struct ExtensionsBuilder {
    blocks: Vec<Box<dyn BlockSpec>>,
    views: Vec<(BlockKind, Rc<dyn BlockView>)>,
    embeds: Vec<(&'static str, &'static str, Rc<dyn EmbedView>)>,
    buttons: bool,
    commands: Vec<Arc<dyn BlockCommand>>,
    tunes: Vec<TuneDef>,
    keys: Vec<KeySpec>,
    clock: Option<Rc<dyn Clock>>,
    calendar: Option<Rc<dyn Calendar>>,
    keep_slow: bool,
    host: Option<Hosted>,
    mention_kinds: Vec<(String, String)>,
}

impl Extensions {
    /// Starts a set; [`ExtensionsBuilder::build`] checks it.
    #[allow(clippy::new_ret_no_self)]
    pub fn new() -> ExtensionsBuilder {
        ExtensionsBuilder::default()
    }
}

impl ExtensionsBuilder {
    /// Adds a block type with no view of its own: one without text is
    /// drawn as the editor draws a block without text.
    pub fn block(mut self, spec: impl BlockSpec) -> Self {
        self.blocks.push(Box::new(spec));
        self
    }

    /// Adds a block type drawn by `view`. A type with text gets the
    /// element of its text to place (`BlockCx::text`).
    pub fn block_with_view(mut self, spec: impl BlockSpec, view: impl BlockView) -> Self {
        self.views.push((spec.schema().kind, Rc::new(view)));
        self.block(spec)
    }

    /// Draws embeds of `engine` with `view` (B50), and gives the insert
    /// menu a row titled `title` that inserts one and asks the host what
    /// it is to show ([`Host::pick_embed`]); without a host there is no
    /// row. The name is one word, as `grid`, or a name as a block type's:
    /// it is written in documents, so it never changes.
    pub fn embed(
        mut self,
        engine: &'static str,
        title: &'static str,
        view: impl EmbedView,
    ) -> Self {
        self.embeds.push((engine, title, Rc::new(view)));
        self
    }

    /// Offers Button in the insert menu (B52): it makes an empty button
    /// and asks the host what it is to do ([`Host::pick_button`]).
    /// Without a host there is no row. Documents show buttons, and a
    /// press runs them, either way.
    pub fn buttons(mut self) -> Self {
        self.buttons = true;
        self
    }

    /// Registers a tune (B23): a setting blocks of every type that takes
    /// it may carry, shown in the block menu as a switch (`Bool`) or a
    /// row per choice. Only the app's own views draw it.
    pub fn tune(mut self, tune: TuneDef) -> Self {
        self.tunes.push(tune);
        self
    }

    /// Adds a command, run by name with `Command::Custom`, from a
    /// block's handle, or later from menu rows and keys.
    pub fn command(mut self, command: impl BlockCommand) -> Self {
        self.commands.push(Arc::new(command));
        self
    }

    /// Binds `keystroke` (as `"ctrl-shift-p"`) to command `command` with
    /// `args`, in the whole editor. It needs Control, the platform key
    /// or Function; Alt without the platform key or Function types
    /// characters on many layouts and is refused. A keystroke the editor
    /// binds itself never reaches it.
    pub fn key(self, keystroke: &'static str, command: &str, args: impl Into<PropValue>) -> Self {
        self.bound(keystroke, None, command, args.into())
    }

    /// As [`ExtensionsBuilder::key`], only while the selection is in a
    /// block of type `kind`, which the command gets as its target. A
    /// key of a type comes before the same key for the whole editor.
    pub fn key_in(
        self,
        kind: &str,
        keystroke: &'static str,
        command: &str,
        args: impl Into<PropValue>,
    ) -> Self {
        self.bound(keystroke, Some(BlockKind::new(kind)), command, args.into())
    }

    fn bound(
        mut self,
        keystroke: &'static str,
        kind: Option<BlockKind>,
        command: &str,
        args: PropValue,
    ) -> Self {
        self.keys.push((keystroke, kind, command.to_owned(), args));
        self
    }

    /// The clock views' calls are timed by (B27); the machine's own
    /// when none is given. Tests give a [`ManualClock`].
    pub fn clock(mut self, clock: impl Clock) -> Self {
        self.clock = Some(Rc::new(clock));
        self
    }

    /// Where the editors given this set read today's date, for the
    /// dates the mention menu offers (Today, Tomorrow, Yesterday); the
    /// machine's clock in UTC when none is given. An app that knows the
    /// person's time zone gives its own; tests give a [`FixedCalendar`].
    pub fn calendar(mut self, calendar: impl Calendar) -> Self {
        self.calendar = Some(Rc::new(calendar));
        self
    }

    /// Counts slow views but never suspends them for it. A view that
    /// panics is still suspended.
    pub fn keep_slow_views(mut self) -> Self {
        self.keep_slow = true;
        self
    }

    /// What the editors given this set ask the app for when they need
    /// the outside (B29). Without a host they open web and mail links
    /// through the platform and nothing else; with one, every such
    /// link goes to [`Host::open_link`]. A second host replaces the
    /// first.
    pub fn host(mut self, host: impl Host) -> Self {
        self.host = Some(Hosted::new(host));
        self
    }

    /// A mention kind of the app's (B29), named `namespace.name` as a
    /// block type is, shown in the mention menu under `title`. The
    /// host is asked for it besides `user`, `page` and `date`.
    pub fn mention_kind(mut self, name: &str, title: &str) -> Self {
        self.mention_kinds.push((name.to_owned(), title.to_owned()));
        self
    }

    /// The set, or the first fault in it: a type not named
    /// `namespace.name`, one registered twice, a schema the registry
    /// refuses, a menu entry that inserts another type, an embed engine
    /// misnamed or given twice, or a command
    /// misnamed, named twice or one too many.
    pub fn build(self) -> Result<Extensions, ExtendError> {
        let specs = Specs::with_tunes(self.blocks, self.tunes).map_err(ExtendError::Block)?;
        let commands = Commands::new(self.commands).map_err(ExtendError::Command)?;
        let keys = AppKeys::new(self.keys).map_err(ExtendError::Key)?;
        let clock = self.clock.unwrap_or_else(|| Rc::new(SystemClock::default()));
        let (mut views, mut rows) = (self.views, Vec::new());
        for (engine, title, view) in self.embeds {
            let (name, view) = embed_view(engine, view);
            let taken = views.iter().any(|(kind, _)| *kind == name);
            if !editor_model::embed::is_engine_name(engine) || taken {
                return Err(ExtendError::Embed(engine.to_owned()));
            }
            views.push((name, view));
            rows.push(embed_entry(engine, title));
        }
        rows.extend(self.buttons.then(editor_blocks::button_entry));
        let specs = specs.with_rows(rows);
        let mut views = BlockViews::new(views, clock, self.keep_slow);
        if let Some(calendar) = self.calendar {
            views = views.with_calendar(calendar);
        }
        let mut seen = std::collections::HashSet::new();
        for (name, _) in &self.mention_kinds {
            if !editor_model::names::is_app_name(name) || !seen.insert(name.as_str()) {
                return Err(ExtendError::MentionKind(name.clone()));
            }
        }
        let kinds = self.mention_kinds;
        let host = self.host.map(|host| host.with_mention_kinds(kinds));
        Ok(Extensions { specs, views, commands, keys, host })
    }
}

/// Why [`ExtensionsBuilder::build`] refused a set.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ExtendError {
    /// A block type was refused.
    Block(RegisterError),
    /// A command was refused.
    Command(CommandError),
    /// A key was refused.
    Key(KeyError),
    /// A mention kind is not named `namespace.name`, or is given twice.
    MentionKind(String),
    /// An embed's engine is misnamed, or given twice.
    Embed(String),
}

impl fmt::Display for ExtendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Block(error) => error.fmt(f),
            Self::Command(error) => error.fmt(f),
            Self::Key(error) => error.fmt(f),
            Self::MentionKind(name) => {
                write!(f, "{name:?} is not a mention kind name, or is given twice")
            }
            Self::Embed(name) => write!(f, "{name:?} is not an engine name, or is given twice"),
        }
    }
}

impl std::error::Error for ExtendError {}
