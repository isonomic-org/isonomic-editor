// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The rule for the names of block types, tunes, commands and mention
//! kinds (B23). A segment is `[a-z][a-z0-9_]*`, at most 32 bytes. An
//! app's name is two to four segments joined by `.`, at most 64 bytes;
//! the first is its namespace. A name with no dot is the standard
//! set's, and the namespace `isonomic` is kept for the editor's own.

/// The longest segment, in bytes.
pub const MOST_SEGMENT_BYTES: usize = 32;
/// The longest name, in bytes.
pub const MOST_NAME_BYTES: usize = 64;
/// The namespace kept for blocks that join the editor's own engines.
pub const RESERVED_NAMESPACE: &str = "isonomic";

/// Whether `segment` is `[a-z][a-z0-9_]*` and at most
/// [`MOST_SEGMENT_BYTES`] long.
pub fn is_segment(segment: &str) -> bool {
    let mut bytes = segment.bytes();
    segment.len() <= MOST_SEGMENT_BYTES
        && bytes.next().is_some_and(|first| first.is_ascii_lowercase())
        && bytes.all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
}

/// Whether `name` is an app's name: two to four segments joined by
/// `.`, at most [`MOST_NAME_BYTES`] long, outside the reserved
/// namespace.
pub fn is_app_name(name: &str) -> bool {
    let segments: Vec<&str> = name.split('.').collect();
    name.len() <= MOST_NAME_BYTES
        && (2..=4).contains(&segments.len())
        && segments.iter().all(|segment| is_segment(segment))
        && segments[0] != RESERVED_NAMESPACE
}

/// Whether `name` is a standard name: one segment.
pub fn is_standard_name(name: &str) -> bool {
    is_segment(name)
}

/// Whether `key` is one of the editor's own property keys, which start
/// with `$` (`$version`, B28).
pub fn is_reserved_key(key: &str) -> bool {
    key.starts_with('$')
}
