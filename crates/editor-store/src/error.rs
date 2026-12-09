// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Errors from the store.

use std::fmt;

use editor_model::ModelError;

#[derive(Debug)]
pub enum StoreError {
    /// The model refused an operation; nothing was changed.
    Model(ModelError),
    /// The replication library refused an operation or an update.
    Replication(String),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Model(error) => write!(f, "{error}"),
            Self::Replication(error) => write!(f, "replication: {error}"),
        }
    }
}

impl std::error::Error for StoreError {}

impl From<ModelError> for StoreError {
    fn from(error: ModelError) -> Self {
        Self::Model(error)
    }
}

pub(crate) fn replication(error: impl fmt::Display) -> StoreError {
    StoreError::Replication(error.to_string())
}
