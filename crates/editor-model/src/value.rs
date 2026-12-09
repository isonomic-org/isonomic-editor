// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// A block property or tune value. Plain data only.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
#[non_exhaustive]
pub enum PropValue {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
    List(Vec<PropValue>),
    Map(BTreeMap<String, PropValue>),
}

impl PropValue {
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_int(&self) -> Option<i64> {
        match self {
            Self::Int(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_text(&self) -> Option<&str> {
        match self {
            Self::Text(v) => Some(v),
            _ => None,
        }
    }
}

impl PropValue {
    /// About how many bytes the value holds: its text, keys and
    /// numbers, nested values included. Walked without recursion.
    pub fn size(&self) -> usize {
        let mut total = 0usize;
        let mut stack = vec![self];
        while let Some(value) = stack.pop() {
            total = total.saturating_add(match value {
                Self::Null | Self::Bool(_) => 1,
                Self::Int(_) | Self::Float(_) => 8,
                Self::Text(text) => text.len(),
                Self::List(items) => {
                    stack.extend(items);
                    1
                }
                Self::Map(map) => {
                    stack.extend(map.values());
                    map.keys().map(String::len).fold(1, usize::saturating_add)
                }
            });
        }
        total
    }
}

impl PropValue {
    /// How deep the value nests: a list or map one level more than its
    /// deepest item (an empty one is one level), any other value none.
    /// Walked without recursion.
    pub fn depth(&self) -> usize {
        let mut most = 0;
        let mut stack = vec![(self, 0usize)];
        while let Some((value, above)) = stack.pop() {
            let items: Box<dyn Iterator<Item = &PropValue>> = match value {
                Self::List(items) => Box::new(items.iter()),
                Self::Map(map) => Box::new(map.values()),
                _ => {
                    most = most.max(above);
                    continue;
                }
            };
            most = most.max(above + 1);
            stack.extend(items.map(|item| (item, above + 1)));
        }
        most
    }
}

/// About how many bytes a block's properties hold, keys included.
pub fn props_size(props: &Props) -> usize {
    props
        .iter()
        .map(|(key, value)| key.len().saturating_add(value.size()))
        .fold(0, usize::saturating_add)
}

impl From<bool> for PropValue {
    fn from(v: bool) -> Self {
        Self::Bool(v)
    }
}

impl From<i64> for PropValue {
    fn from(v: i64) -> Self {
        Self::Int(v)
    }
}

impl From<&str> for PropValue {
    fn from(v: &str) -> Self {
        Self::Text(v.to_owned())
    }
}

impl From<String> for PropValue {
    fn from(v: String) -> Self {
        Self::Text(v)
    }
}

/// Properties keyed by name. Ordered, so output is deterministic.
pub type Props = BTreeMap<String, PropValue>;
