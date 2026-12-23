// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The stable surface of the extension API (B28): every name an app may
//! rely on, named here so that removing or renaming one fails to build.
//! This file only grows.

#![allow(dead_code, unused_imports)]

use isonomic_editor::extend::{
    ADVANCED_GROUP, API_LEVEL, BASIC_GROUP, BlockCommand, BlockCx, BlockHandle, BlockKind,
    BlockRef, BlockSchema, BlockSelection, BlockSpec, BlockView, Calendar, ChildPolicy, Clock,
    CommandArgs, CommandCx, CommandError, ContentKind, DeclaredSpec, Edit, Enter, ExtendError,
    Extensions, ExtensionsBuilder, Fault, FaultKind, FixedCalendar, Forms, Frame, InputRule,
    KeyError, MANIFEST_FORMAT, MEDIA_GROUP, MOST_ARGS_BYTES, MOST_ARGS_DEPTH, MOST_COMMANDS,
    MOST_FORM_BYTES, MOST_KEYS, MOST_KEYWORDS, MOST_MANIFEST_BYTES, MOST_MENU_ITEMS,
    MOST_MENU_ROWS, MOST_ONLY_CHILDREN, MOST_ONLY_TUNES, MOST_PREFIX_BYTES, MOST_RULES,
    MOST_TITLE_BYTES, MOST_TUNES, ManifestError, ManualClock, MenuEntry, MenuItem, OTHER_GROUP,
    Preset, PropDef, PropRule, PropType, PropValue, Props, RENDER_BUDGET, RENDER_STRIKE,
    RegisterError, STRIKES_TO_SUSPEND, SystemCalendar, SystemClock, TuneChoice, TuneDef,
    TunePolicy, read_manifest, sanitize_html,
};
use isonomic_editor::host::{
    Host, HostError, HostFuture, Hosted, ImageLoad, Incoming, LinkPreview, MentionHit, Pick,
    Progress, Source, Stored, deny, none,
};
use isonomic_editor::import::{Format, Unknown};
use isonomic_editor::live::{Agent, Link, LinkState, LocalChannel, Transport};
use isonomic_editor::model::{
    Align, CellKey, Column, ColumnSetting, Date, Document, InlineAtom, MarkKind, RichText,
    Selection, Span, TableDraft, TextMark,
};
use isonomic_editor::{Change, Command, Editor, Options, Peer};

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
    let entry = MenuEntry::new("Names", &["names"], "acme.names").props(Props::new());
    let _: &'static str = entry.group("Acme").header();
    let _: [&str; 4] = [BASIC_GROUP, ADVANCED_GROUP, MEDIA_GROUP, OTHER_GROUP];
    let _ = |change: &Change| {
        matches!(change, Change::Faulted(_) | Change::Folded | Change::SharedEdited(_))
    };
    let folded: Vec<isonomic_editor::model::BlockId> = editor.collapsed_toggles(cx);
    editor.set_collapsed_toggles(folded, cx);
    let _ = Command::PasteHtml(String::new());
    let _: Option<String> = editor.selection_html(cx);
    let _: Option<Format> = Format::from_name("notes.md");
    let _: Format = Format::sniff("# Notes");
    let imported = Editor::import("# Notes", Format::Markdown, Options::new(1), cx);
    let _ = imported.map(|(_, unknown): (Editor, Vec<Unknown>)| unknown.first().map(|u| u.count));
    let _: bool = editor.is_suspended("acme.names", cx);
    let _ = BlockSchema::new("acme.names", ContentKind::None, ChildPolicy::None).version(2);
}

/// What a view and a command reach, named without being run.
fn view_reach(block: &BlockCx<'_>, handle: &BlockHandle, cx: &mut isonomic_editor::ui::App) {
    let _: Option<&Hosted> = block.host();
    let id = handle.id();
    let _ = handle.edit_grouped(cx, "acme.names.key", |_| Some(Edit::new().set_prop(id, "n", 1)));
    let _ = handle.settle(cx, |_| Some(Edit::new().set_prop(id, "n", 2)));
    let _ = |mark: TextMark, kind: MarkKind| {
        Edit::new().add_mark(id, 0..1, mark).remove_mark(id, 0..1, kind)
    };
}

fn command_reach(cx: &mut CommandCx<'_>) {
    let _: bool = cx.is_known("acme.names");
    let _: Option<&BlockSchema> = cx.schema("acme.names");
    let (id, row, column) = (cx.new_id(), cx.new_row(), cx.new_column());
    let cell = CellKey::new(row, column);
    let table = TableDraft::new(vec![row], vec![Column::new(column)]);
    let _ = |mark: TextMark, kind: MarkKind| {
        Edit::new()
            .insert_table(None, 0, id, table.cell(cell, Default::default()), Props::new())
            .insert_row(id, 1, row)
            .move_row(id, row, 0)
            .remove_row(id, row)
            .insert_column(id, 1, Column::new(column))
            .move_column(id, column, 0)
            .set_column(id, column, ColumnSetting::Align(Some(Align::Left)))
            .remove_column(id, column)
            .replace_cell_text(id, cell, 0..0, "a")
            .add_cell_mark(id, cell, 0..1, mark)
            .remove_cell_mark(id, cell, 0..1, kind)
            .select(Selection::cell_caret(id, cell, 1))
    };
}

/// The reader of rich text, over a block's text and a cell's.
fn rich_reach(doc: &Document, id: isonomic_editor::model::BlockId, cell: CellKey) {
    let Some(block) = doc.get(id) else { return };
    let texts = RichText::of_block(block)
        .into_iter()
        .chain(block.content.table().and_then(|table| RichText::of_cell(table, cell)));
    for text in texts {
        let _: (&str, usize, bool) = (text.text(), text.len(), text.is_empty());
        let _: Option<std::ops::Range<usize>> = text.ranges(MarkKind::Bold).next().map(|r| r.0);
        for span in text.spans() {
            let span: Span<'_> = span;
            let _ = (span.range(), span.text(), span.is_plain(), span.has(MarkKind::Link));
            let _: Option<&str> = span.value(MarkKind::Link);
            let _: Vec<MarkKind> = span.marks().collect();
            let _: Option<InlineAtom<'_>> = span.atom();
        }
        for atom in text.atoms() {
            let _ = (atom.kind(), atom.range(), atom.attr("label"), atom.attrs().count());
        }
    }
    let _ = RichText::new;
}

/// Live editing, as an app joins a channel.
fn live_reach<T: Transport>(
    editor: &Editor,
    transport: T,
    cx: &mut isonomic_editor::ui::App,
) -> Result<(), isonomic_editor::Error> {
    let link: Link = editor.link(transport, "Ada", cx);
    let _ = link.subscribe(cx, |_: LinkState, _| {});
    link.receive(&[], cx);
    let _ = link.state(cx) == LinkState::Closed;
    link.close(cx);
    let channel = LocalChannel::new().frame_budget(1024);
    let agent: Agent = editor.agent("Helper", 3, cx)?;
    let _ = (channel.join(editor, "Ada", cx), channel.join_agent(&agent, cx));
    let id = agent.insert_after(None, "paragraph", "", cx)?;
    agent.begin(isonomic_editor::model::Position::new(id, 0), cx)?;
    agent.write("", cx)?;
    let _: (bool, bool) = (agent.finish(cx), agent.undo(cx));
    let _ = (agent.name(cx), agent.document(cx), agent.markdown(cx));
    Ok(())
}

/// A transport with only what the trait requires.
struct Nowhere;

impl Transport for Nowhere {
    fn send(&self, _: Vec<u8>) {}
}

#[test]
fn the_stable_names_exist() {
    let _ = live_reach::<Nowhere>;
    let _ = (entry_points, view_reach, command_reach, rich_reach);
    let _: u32 = API_LEVEL;
}

/// A calendar, as an app gives one.
struct Today;

impl Calendar for Today {
    fn today(&self) -> Date {
        Date::default()
    }
}
