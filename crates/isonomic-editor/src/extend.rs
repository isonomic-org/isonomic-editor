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

use editor_blocks::Specs;
pub use editor_blocks::{BlockSpec, MenuEntry};
pub use editor_model::{
    BlockKind, BlockRef, BlockSchema, ChildPolicy, ContentKind, PropDef, PropRule, PropType,
    PropValue, Props, RegisterError,
};

/// The block types an app adds to the standard set, checked once and
/// shared by every editor given it through
/// [`crate::Options::extensions`]. Cheap to clone; it never changes.
#[derive(Clone, Debug)]
pub struct Extensions {
    pub(crate) specs: Specs,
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
}

impl Extensions {
    /// Starts a set; [`ExtensionsBuilder::build`] checks it.
    #[allow(clippy::new_ret_no_self)]
    pub fn new() -> ExtensionsBuilder {
        ExtensionsBuilder::default()
    }
}

impl ExtensionsBuilder {
    /// Adds a block type.
    pub fn block(mut self, spec: impl BlockSpec) -> Self {
        self.blocks.push(Box::new(spec));
        self
    }

    /// The set, or the first fault in it: a type not named
    /// `namespace.name`, one registered twice, a schema the registry
    /// refuses, or a menu entry that inserts another type.
    pub fn build(self) -> Result<Extensions, RegisterError> {
        Ok(Extensions { specs: Specs::with(self.blocks)? })
    }
}
