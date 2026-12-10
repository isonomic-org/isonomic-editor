// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tables in the view (B38): rows of the index, cells as text leaves,
//! the caret, typing and input methods in a cell, selecting cells with
//! the keys and the pointer (B37), and cells read as the view draws
//! them and in the background (B36).

extern crate ui as gpui;

mod clipboard;
#[path = "../common/mod.rs"]
mod common;
mod drags;
mod drawing;
mod find;
mod grips;
mod heights;
mod keys;
mod pointer;
mod reads;
mod roles;
mod selection;
mod support;
mod widths;
