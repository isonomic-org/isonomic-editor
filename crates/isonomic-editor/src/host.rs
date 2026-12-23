// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What an editor asks the app for when it needs the outside (B29).
//! Part of the stable surface. The editor never opens an address, reads a path or fetches
//! anything itself. Every method of [`Host`] has a default that
//! denies, so a host is written only as far as the app has something
//! to offer; it is given with [`crate::extend::ExtensionsBuilder::host`].
//!
//! Links go through it: a click on a web or mail address, with the
//! command modifier, goes to [`Host::open_link`] instead of the
//! platform; links to blocks of the document are followed by the
//! editor. So do images and files: with a host, the insert menu offers
//! Image and File, which make an empty block and call [`Host::pick`];
//! the chosen file goes to [`Host::store`], and the reference and facts
//! it gives back are settled into the block with no undo step of their
//! own. Pasted images and files, and files dropped from outside the
//! app, go to [`Host::store`] the same way. Image blocks are drawn
//! from [`Host::image`]; a click on a file block calls
//! [`Host::open_file`]. Typing `@` opens the mention menu
//! from [`Host::search_mentions`], for the standard kinds and those of
//! `ExtensionsBuilder::mention_kind`; a mention in view shows the label
//! [`Host::mention`] gives for it, asked once per kind and ID, without
//! writing it into the document; a bookmark block's preview comes
//! from [`Host::preview_link`], asked once. A host call, or its future, that panics counts as a
//! denial and is reported by `Editor::faults` as `FaultKind::Host`.
//!
//! ```
//! use std::cell::RefCell;
//! use std::rc::Rc;
//!
//! use isonomic_editor::extend::Extensions;
//! use isonomic_editor::host::Host;
//!
//! #[derive(Default)]
//! struct AppHost {
//!     opened: Rc<RefCell<Vec<String>>>,
//! }
//!
//! impl Host for AppHost {
//!     fn open_link(&self, url: &str, _: &mut isonomic_editor::ui::App) -> bool {
//!         self.opened.borrow_mut().push(url.to_owned());
//!         true
//!     }
//! }
//!
//! let extensions = Extensions::new().host(AppHost::default()).build().expect("a sound set");
//! # let _ = extensions;
//! ```

pub use editor_gpui::host::{
    Host, HostError, HostFuture, Hosted, ImageLoad, Incoming, LinkPreview, MentionHit, NewShared,
    Pick, Progress, SharedDoc, Source, Stored, TemplateHit, deny, none,
};
