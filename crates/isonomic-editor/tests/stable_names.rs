// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The stable surface of the extension API (B28): every name an app may
//! rely on, named here so that removing or renaming one fails to build.
//! This file only grows.

#![allow(dead_code, unused_imports)]

use isonomic_editor::extend::{
    API_LEVEL, BlockCommand, BlockCx, BlockHandle, BlockKind, BlockRef, BlockSchema,
    BlockSelection, BlockSpec, BlockView, ChildPolicy, Clock, CommandArgs, CommandCx, CommandError,
    ContentKind, DeclaredSpec, Edit, Enter, ExtendError, Extensions, ExtensionsBuilder, Fault,
    FaultKind, Forms, Frame, InputRule, KeyError, MANIFEST_FORMAT, MOST_ARGS_BYTES,
    MOST_ARGS_DEPTH, MOST_COMMANDS, MOST_FORM_BYTES, MOST_KEYS, MOST_KEYWORDS, MOST_MANIFEST_BYTES,
    MOST_MENU_ITEMS, MOST_MENU_ROWS, MOST_ONLY_CHILDREN, MOST_PREFIX_BYTES, MOST_RULES,
    MOST_TITLE_BYTES, MOST_TUNES, ManifestError, ManualClock, MenuEntry, MenuItem, Preset, PropDef,
    PropRule, PropType, PropValue, Props, RENDER_BUDGET, RENDER_STRIKE, RegisterError,
    STRIKES_TO_SUSPEND, SystemClock, TuneChoice, TuneDef, TunePolicy, read_manifest, sanitize_html,
};
use isonomic_editor::host::{
    Host, HostError, HostFuture, ImageLoad, Incoming, LinkPreview, MentionHit, Pick, Progress,
    Source, Stored, deny, none,
};
use isonomic_editor::{Change, Command, Editor, Options};

/// The traits, as an app implements them with nothing but what they
/// require: each further method has a default.
struct Spec;

impl BlockSpec for Spec {
    fn name(&self) -> &'static str {
        "acme.names"
    }

    fn schema(&self) -> BlockSchema {
        BlockSchema::new("acme.names", ContentKind::None, ChildPolicy::None)
    }
}

struct View;

impl BlockView for View {
    fn render(
        &self,
        _: &BlockCx<'_>,
        _: &mut isonomic_editor::ui::Window,
        _: &mut isonomic_editor::ui::App,
    ) -> isonomic_editor::ui::AnyElement {
        isonomic_editor::ui::IntoElement::into_any_element(isonomic_editor::ui::div())
    }
}

struct Nothing;

impl Host for Nothing {}

/// The ways in that the API promises, as functions so they are checked
/// without being run.
fn entry_points(editor: &Editor, cx: &mut isonomic_editor::ui::App) {
    let built: Result<Extensions, ExtendError> =
        Extensions::new().block_with_view(Spec, View).host(Nothing).build();
    let options = Options::new(1);
    let options = match built {
        Ok(extensions) => options.extensions(extensions),
        Err(_) => options,
    };
    let _ = options;
    let _: Vec<Fault> = editor.faults(cx);
    let _: bool = editor.resume("acme.names", cx);
    let _: String = editor.readable_markdown(cx);
    let _ = Command::Custom { name: "acme.names.go".into(), args: CommandArgs::default() };
    let _ = MenuEntry::new("Names", &["names"], "acme.names").props(Props::new());
    let _ = |change: &Change| matches!(change, Change::Faulted(_));
}

#[test]
fn the_stable_names_exist() {
    let _ = entry_points;
    let _: u32 = API_LEVEL;
}
