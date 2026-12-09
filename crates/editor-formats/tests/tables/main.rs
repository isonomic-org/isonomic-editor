// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tables in canonical JSON (B40): the reserved property `$table`,
//! written and read, by a reader that knows tables and by one that
//! does not, and damaged values read without error; and tables in
//! Markdown, HTML and plain text.

mod damaged;
mod html;
mod limits;
mod markdown;
mod markdown_fit;
mod markdown_limits;
mod plain;
mod read;
mod support;
mod write;
