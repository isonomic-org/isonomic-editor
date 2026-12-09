// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The standard set passes the checks of registration.

#[test]
fn the_standard_set_registers_whole() {
    let registry = editor_blocks::try_registry_of(&editor_blocks::standard()).expect("no fault");
    for spec in editor_blocks::standard() {
        assert!(registry.is_known(&spec.schema().kind));
    }
}
