// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What an editor asks the app for when it needs the outside (B29),
//! behind the `extend-preview` feature while the extension API is
//! built. The editor never opens an address, reads a path or fetches
//! anything itself. Every method of [`Host`] has a default that
//! denies, so a host is written only as far as the app has something
//! to offer; it is given with [`crate::extend::ExtensionsBuilder::host`].
//!
//! So far links go through it: a click on a web or mail address, with
//! the command modifier, goes to [`Host::open_link`] instead of the
//! platform. Links to blocks of the document are followed by the
//! editor. The other methods are not called yet.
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
//!     fn open_link(&self, url: &str) -> bool {
//!         self.opened.borrow_mut().push(url.to_owned());
//!         true
//!     }
//! }
//!
//! let extensions = Extensions::new().host(AppHost::default()).build().expect("a sound set");
//! # let _ = extensions;
//! ```

pub use editor_gpui::host::{
    Host, HostError, HostFuture, ImageLoad, Incoming, LinkPreview, MentionHit, Pick, Progress,
    Source, Stored, deny, none,
};
