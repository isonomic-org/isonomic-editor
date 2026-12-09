// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! An app's own block types (docs/spec/extension.md), behind the
//! `extend-preview` feature while the extension API is built: what
//! is here may still change.
//!
//! ```
//! use isonomic_editor::extend::*;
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
//!         vec![MenuEntry { title: "Poll", keywords: &["vote"], kind: "acme.poll", props: Props::new() }]
//!     }
//! }
//!
//! let extensions = Extensions::new().block(Poll).build().expect("a sound set");
//! # let _ = extensions;
//! ```

use std::rc::Rc;

use editor_blocks::Specs;
pub use editor_blocks::{BlockSpec, MenuEntry};
pub use editor_gpui::Preset;
use editor_gpui::extend::BlockViews;
pub use editor_gpui::extend::{
    BlockCx, BlockHandle, BlockSelection, BlockView, Clock, Fault, FaultKind, ManualClock,
    RENDER_BUDGET, RENDER_STRIKE, STRIKES_TO_SUSPEND, SystemClock,
};
pub use editor_model::{
    BlockKind, BlockRef, BlockSchema, ChildPolicy, ContentKind, PropDef, PropRule, PropType,
    PropValue, Props, RegisterError,
};

/// The block types an app adds to the standard set, with their views,
/// checked once and shared by every editor given it through
/// [`crate::Options::extensions`]. Cheap to clone; it never changes.
/// Not `Send`, as views are not.
#[derive(Clone, Debug)]
pub struct Extensions {
    pub(crate) specs: Specs,
    pub(crate) views: BlockViews,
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
    clock: Option<Rc<dyn Clock>>,
    keep_slow: bool,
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

    /// Adds a block type drawn by `view`. So far a view draws only a
    /// type without text (`ContentKind::None`); a type with text keeps
    /// the editor's own drawing.
    pub fn block_with_view(mut self, spec: impl BlockSpec, view: impl BlockView) -> Self {
        self.views.push((spec.schema().kind, Rc::new(view)));
        self.block(spec)
    }

    /// The clock views' calls are timed by (B27); the machine's own
    /// when none is given. Tests give a [`ManualClock`].
    pub fn clock(mut self, clock: impl Clock) -> Self {
        self.clock = Some(Rc::new(clock));
        self
    }

    /// Counts slow views but never suspends them for it. A view that
    /// panics is still suspended.
    pub fn keep_slow_views(mut self) -> Self {
        self.keep_slow = true;
        self
    }

    /// The set, or the first fault in it: a type not named
    /// `namespace.name`, one registered twice, a schema the registry
    /// refuses, or a menu entry that inserts another type.
    pub fn build(self) -> Result<Extensions, RegisterError> {
        let specs = Specs::with(self.blocks)?;
        let clock = self.clock.unwrap_or_else(|| Rc::new(SystemClock::default()));
        let views = BlockViews::new(self.views, clock, self.keep_slow);
        Ok(Extensions { specs, views })
    }
}
