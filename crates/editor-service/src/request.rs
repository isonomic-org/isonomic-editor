// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use editor_model::{BlockId, PropValue, Props};
use serde::Deserialize;

use crate::{Code, Refusal};

/// Operations in one edit.
pub const MOST_OPERATIONS: usize = 1_000;

/// One call. The schemas in [`crate::TOOLS`] say what each part is.
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    Read(Read),
    Edit(Vec<Operation>),
    Stream(Stream),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    #[default]
    Markdown,
    Json,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Read {
    #[serde(default)]
    pub format: Format,
    pub under: Option<BlockId>,
    pub from: Option<BlockId>,
    pub to: Option<BlockId>,
    pub limit: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Edge {
    Start,
    End,
}

/// Where a block goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Beside this block, after it.
    After(BlockId),
    /// Inside this block, after what is there.
    Into(BlockId),
    /// At an edge of the document.
    At(Edge),
}

/// One block, given by its parts.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewBlock {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub props: Props,
    #[serde(default)]
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Operation {
    Insert {
        after: Option<BlockId>,
        into: Option<BlockId>,
        at: Option<Edge>,
        markdown: Option<String>,
        block: Option<NewBlock>,
    },
    ReplaceText {
        id: BlockId,
        find: Option<String>,
        range: Option<(usize, usize)>,
        text: Option<String>,
        markdown: Option<String>,
    },
    SetProps {
        id: BlockId,
        props: BTreeMap<String, Option<PropValue>>,
    },
    SetType {
        id: BlockId,
        #[serde(rename = "type")]
        kind: String,
    },
    Move {
        id: BlockId,
        after: Option<BlockId>,
        into: Option<BlockId>,
        at: Option<Edge>,
    },
    Delete {
        id: BlockId,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Stream {
    Open {
        id: Option<BlockId>,
        after: Option<BlockId>,
        into: Option<BlockId>,
        at: Option<Edge>,
        #[serde(rename = "type")]
        kind: Option<String>,
    },
    Append {
        text: String,
    },
    Close {},
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Edit {
    operations: Vec<Operation>,
}

impl Request {
    /// Reads a call of the tool `name`.
    pub fn parse(name: &str, args: &str) -> Result<Self, Refusal> {
        let bad = |error: serde_json::Error| Refusal::new(Code::BadRequest, error.to_string());
        Ok(match name {
            "doc.read" => Self::Read(serde_json::from_str(args).map_err(bad)?),
            "doc.edit" => {
                let edit: Edit = serde_json::from_str(args).map_err(bad)?;
                Self::Edit(edit.operations)
            }
            "doc.stream" => Self::Stream(serde_json::from_str(args).map_err(bad)?),
            _ => return Err(Refusal::new(Code::BadRequest, format!("there is no tool {name:?}"))),
        })
    }
}

impl Place {
    /// The one place given.
    pub(crate) fn of(
        after: Option<BlockId>,
        into: Option<BlockId>,
        at: Option<Edge>,
    ) -> Result<Self, Refusal> {
        match (after, into, at) {
            (Some(id), None, None) => Ok(Self::After(id)),
            (None, Some(id), None) => Ok(Self::Into(id)),
            (None, None, Some(edge)) => Ok(Self::At(edge)),
            _ => Err(Refusal::new(Code::BadRequest, "give one of `after`, `into` and `at`")),
        }
    }
}
