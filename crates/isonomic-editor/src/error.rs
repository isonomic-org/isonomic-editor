// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;

/// Why an [`crate::Editor`] call failed. Nothing changed when one is
/// returned.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The bytes are not a saved document.
    Open(String),
    /// The document could not be written out.
    Save(String),
    /// The bytes are not updates, or not a version.
    Update(String),
    /// No shared document of that ID is open in this editor.
    NotOpen,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Open(why) => write!(f, "cannot open the document: {why}"),
            Error::Save(why) => write!(f, "cannot save the document: {why}"),
            Error::NotOpen => f.write_str("no such shared document is open"),
            Error::Update(why) => write!(f, "cannot apply the update: {why}"),
        }
    }
}

impl std::error::Error for Error {}
