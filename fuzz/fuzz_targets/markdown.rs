// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

#![no_main]

libfuzzer_sys::fuzz_target!(|data: &[u8]| editor_qa::fuzz::markdown(data));
