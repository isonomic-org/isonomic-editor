// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! An app's own commands (B26): pure functions from the snapshot, the
//! selection, the block they target and plain-data arguments to an
//! [`Edit`], which the editor applies as one transaction. A command
//! reads nothing else and changes nothing itself.

use std::collections::HashMap;
use std::fmt;
use std::ops::Range;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use editor_model::{
    BlockDraft, BlockId, BlockKind, Document, IdSource, InlineText, Intent, Mark, MarkKind, Op,
    PropValue, Props, Registry, Selection, Transaction, names,
};

/// The most bytes a command's arguments hold, about as
/// [`PropValue::size`] counts them (B27).
pub const MOST_ARGS_BYTES: usize = 64 * 1024;

/// The deepest a command's arguments nest (B27).
pub const MOST_ARGS_DEPTH: usize = 64;

/// The most commands an app registers (B27).
pub const MOST_COMMANDS: usize = 1024;

/// A command an app adds. Named by the rule for type names, as
/// `acme.poll.close`; its arguments are one plain value.
pub trait BlockCommand: Send + Sync + 'static {
    fn name(&self) -> &str;

    /// The edit to make, or `None` to make none. The same inputs give
    /// the same edit.
    fn run(&self, cx: &mut CommandCx<'_>, args: &PropValue) -> Option<Edit>;

    /// Whether the command can run now, for a menu row's state.
    fn is_enabled(&self, _cx: &CommandCx<'_>) -> bool {
        true
    }
}

/// What a command gets: the snapshot, the selection, the block it was
/// run on when it was run from a block's menu or handle, and a source
/// of new block IDs.
pub struct CommandCx<'a> {
    doc: &'a Document,
    selection: &'a Selection,
    target: Option<BlockId>,
    ids: &'a mut dyn IdSource,
}

impl<'a> CommandCx<'a> {
    #[doc(hidden)]
    pub fn new(
        doc: &'a Document,
        selection: &'a Selection,
        target: Option<BlockId>,
        ids: &'a mut dyn IdSource,
    ) -> Self {
        Self { doc, selection, target, ids }
    }

    pub fn document(&self) -> &'a Document {
        self.doc
    }

    pub fn selection(&self) -> &'a Selection {
        self.selection
    }

    /// The block the command was run on, from its menu or its handle.
    pub fn target(&self) -> Option<BlockId> {
        self.target
    }

    #[doc(hidden)]
    pub fn registry(&self) -> &'a Registry {
        self.doc.registry()
    }

    /// Whether this editor knows block type `kind`.
    pub fn is_known(&self, kind: &str) -> bool {
        self.doc.registry().is_known(&editor_model::BlockKind::new(kind))
    }

    /// The schema of block type `kind`, when this editor knows it.
    pub fn schema(&self, kind: &str) -> Option<&'a editor_model::BlockSchema> {
        self.doc.registry().get(&editor_model::BlockKind::new(kind))
    }

    /// An ID for a block the edit inserts, never used before.
    pub fn new_id(&mut self) -> BlockId {
        self.ids.next_id()
    }
}

/// A change to the document, built from the primitive operations, and
/// the selection to show after it. Applied whole or not at all, under
/// every rule of the store; one applied edit is one undo step.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Edit {
    ops: Vec<Op>,
    selection: Option<Selection>,
}

impl Edit {
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts a block of `kind` with `props` and plain `text` as child
    /// `index` of `parent` (the top level when `None`), under the ID
    /// `id` from [`CommandCx::new_id`].
    pub fn insert_block(
        mut self,
        parent: Option<BlockId>,
        index: usize,
        id: BlockId,
        kind: &str,
        props: Props,
        text: &str,
    ) -> Self {
        let mut block = BlockDraft::new(id, kind).text(InlineText::plain(text));
        block.props = props;
        self.ops.push(Op::InsertBlock { parent, index, block });
        self
    }

    /// Removes a block and everything under it.
    pub fn remove_block(mut self, id: BlockId) -> Self {
        self.ops.push(Op::RemoveBlock { id });
        self
    }

    /// Moves a block to child `index` of `parent`, counted after it has
    /// left its old place.
    pub fn move_block(mut self, id: BlockId, parent: Option<BlockId>, index: usize) -> Self {
        self.ops.push(Op::MoveBlock { id, parent, index });
        self
    }

    pub fn set_kind(mut self, id: BlockId, kind: &str) -> Self {
        self.ops.push(Op::SetKind { id, kind: BlockKind::new(kind) });
        self
    }

    pub fn set_prop(mut self, id: BlockId, key: &str, value: impl Into<PropValue>) -> Self {
        let (key, value) = (key.to_owned(), Some(value.into()));
        self.ops.push(Op::SetProp { id, key, value });
        self
    }

    /// Clears a property, which then reads as its default.
    pub fn clear_prop(mut self, id: BlockId, key: &str) -> Self {
        self.ops.push(Op::SetProp { id, key: key.to_owned(), value: None });
        self
    }

    pub fn set_tune(mut self, id: BlockId, key: &str, value: impl Into<PropValue>) -> Self {
        let (key, value) = (key.to_owned(), Some(value.into()));
        self.ops.push(Op::SetTune { id, key, value });
        self
    }

    pub fn clear_tune(mut self, id: BlockId, key: &str) -> Self {
        self.ops.push(Op::SetTune { id, key: key.to_owned(), value: None });
        self
    }

    /// Replaces `range` of a block's text, in UTF-8 bytes, with plain
    /// `with`; an empty range inserts.
    pub fn replace_text(mut self, id: BlockId, range: Range<usize>, with: &str) -> Self {
        self.ops.push(Op::ReplaceText { id, range, with: InlineText::plain(with) });
        self
    }

    pub fn add_mark(mut self, id: BlockId, range: Range<usize>, mark: Mark) -> Self {
        self.ops.push(Op::AddMark { id, range, mark });
        self
    }

    pub fn remove_mark(mut self, id: BlockId, range: Range<usize>, kind: MarkKind) -> Self {
        self.ops.push(Op::RemoveMark { id, range, kind });
        self
    }

    /// The selection to show after the edit.
    pub fn select(mut self, selection: Selection) -> Self {
        self.selection = Some(selection);
        self
    }

    pub fn is_empty(&self) -> bool {
        self.ops.is_empty()
    }

    /// The transaction the edit is, with `intent`. For the editor's
    /// own crates: the model's transactions are not part of the stable
    /// surface.
    #[doc(hidden)]
    pub fn into_transaction(self, intent: Intent) -> Transaction {
        let mut tx = Transaction::new(intent);
        tx.ops = self.ops;
        tx.selection = self.selection;
        tx
    }
}

/// Why a command was not registered.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum CommandError {
    /// Its name breaks the rule for an app's names.
    Name(String),
    /// A command of that name is registered already.
    Twice(String),
    /// More than [`MOST_COMMANDS`].
    TooMany,
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Name(name) => write!(f, "{name:?} is not a command name"),
            Self::Twice(name) => write!(f, "{name:?} is registered twice"),
            Self::TooMany => write!(f, "more than {MOST_COMMANDS} commands"),
        }
    }
}

impl std::error::Error for CommandError {}

/// An app's commands by name. Cheap to clone.
#[derive(Clone, Default)]
pub struct Commands {
    by_name: Arc<HashMap<String, Arc<dyn BlockCommand>>>,
}

impl fmt::Debug for Commands {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut names: Vec<&str> = self.by_name.keys().map(String::as_str).collect();
        names.sort_unstable();
        f.debug_struct("Commands").field("names", &names).finish()
    }
}

impl Commands {
    /// `commands`, each named by the rule for an app's names, once, and
    /// at most [`MOST_COMMANDS`] of them. The first fault is returned.
    pub fn new(commands: Vec<Arc<dyn BlockCommand>>) -> Result<Self, CommandError> {
        if commands.len() > MOST_COMMANDS {
            return Err(CommandError::TooMany);
        }
        let mut by_name = HashMap::new();
        for command in commands {
            let name = command.name().to_owned();
            if !names::is_app_name(&name) {
                return Err(CommandError::Name(name));
            }
            if by_name.contains_key(&name) {
                return Err(CommandError::Twice(name));
            }
            by_name.insert(name, command);
        }
        Ok(Self { by_name: Arc::new(by_name) })
    }

    pub fn get(&self, name: &str) -> Option<&Arc<dyn BlockCommand>> {
        self.by_name.get(name)
    }

    pub fn is_empty(&self) -> bool {
        self.by_name.is_empty()
    }

    /// The transaction command `name` makes with `args`, or `None` when
    /// no command has that name, the arguments are past the limits, the
    /// command says it cannot run, returns nothing or an empty edit, or
    /// panics.
    pub fn run(&self, name: &str, cx: &mut CommandCx<'_>, args: &PropValue) -> Option<Transaction> {
        let command = self.get(name)?;
        if !args_fit(args) || !self.is_enabled(name, cx) {
            return None;
        }
        let edit = catch_unwind(AssertUnwindSafe(|| command.run(cx, args))).ok()??;
        (!edit.is_empty()).then(|| edit.into_transaction(Intent::Command))
    }

    /// Whether command `name` is registered and says it can run. A
    /// command that panics cannot.
    pub fn is_enabled(&self, name: &str, cx: &CommandCx<'_>) -> bool {
        let Some(command) = self.get(name) else { return false };
        catch_unwind(AssertUnwindSafe(|| command.is_enabled(cx))).unwrap_or(false)
    }
}

/// Whether arguments are within [`MOST_ARGS_BYTES`] and
/// [`MOST_ARGS_DEPTH`].
pub fn args_fit(args: &PropValue) -> bool {
    args.size() <= MOST_ARGS_BYTES && args.depth() <= MOST_ARGS_DEPTH
}
