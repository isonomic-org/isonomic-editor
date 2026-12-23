// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What an [`crate::Editor`] handle points at: the state and the view,
//! and the one subscription that turns the state's events into
//! [`Change`]s. It outlives the state, so subscribers stay subscribed
//! when [`crate::Editor::load`] puts another document in place.

use editor_gpui::{EditorEvent, EditorState, EditorView, Preset};
use ui::{AppContext as _, Context, Entity, EventEmitter, Subscription};

use crate::change::Change;
use crate::editor::Mode;

pub(crate) struct Inner {
    pub(crate) state: Entity<EditorState>,
    pub(crate) view: Entity<EditorView>,
    pub(crate) mode: Mode,
    pub(crate) read_only: bool,
    /// The block types this editor knows, kept for documents it loads.
    pub(crate) specs: editor_blocks::Specs,
    /// The app's commands, given to every document it loads.
    commands: editor_commands::Commands,
    events: [Subscription; 2],
    /// The state's count of fold changes last told as [`Change::Folded`].
    folds: u64,
    /// What its links go on from.
    pub(crate) voice: crate::live::Voice,
}

impl EventEmitter<Change> for Inner {}

impl Inner {
    pub(crate) fn new(
        state: Entity<EditorState>,
        mode: Mode,
        read_only: bool,
        ((specs, views, commands, keys), host): (
            (
                editor_blocks::Specs,
                editor_gpui::extend::BlockViews,
                editor_commands::Commands,
                editor_gpui::extend::AppKeys,
            ),
            Option<editor_gpui::host::Hosted>,
        ),
        cx: &mut Context<Self>,
    ) -> Self {
        let given = commands.clone();
        state.update(cx, |state, _| state.set_commands(given));
        let view = cx.new(|cx| {
            let mut view = EditorView::new(state.clone(), cx);
            view.set_views(views, cx);
            view.set_keys(keys);
            view.set_host(host, cx);
            view
        });
        let events = Self::forward(&state, cx);
        let inner = Self {
            state,
            view,
            mode,
            read_only,
            specs,
            commands,
            events,
            folds: 0,
            voice: Default::default(),
        };
        inner.sync_preset(cx);
        inner
    }

    fn forward(state: &Entity<EditorState>, cx: &mut Context<Self>) -> [Subscription; 2] {
        let events = cx.subscribe(state, |_, _, event: &EditorEvent, cx| {
            if let Some(change) = Change::of(event) {
                cx.emit(change);
            }
        });
        // Folding is no event of the state: it is seen when the state
        // next notifies.
        let folds = cx.observe(state, |inner, state, cx| {
            let folds = state.read(cx).fold_changes();
            if folds != inner.folds {
                inner.folds = folds;
                cx.emit(Change::Folded);
            }
        });
        [events, folds]
    }

    /// Gives the state the preset that the mode and read-only say.
    pub(crate) fn sync_preset(&self, cx: &mut Context<Self>) {
        let preset = match (self.read_only, self.mode) {
            (true, _) => Preset::ReadOnly,
            (false, Mode::Document) => Preset::Document,
            (false, Mode::Compact) => Preset::Compact,
        };
        let grows = self.mode == Mode::Compact;
        self.state.update(cx, |state, cx| {
            if state.preset() != preset {
                state.set_preset(preset, cx);
            }
            // A compact editor grows with its text, read-only or not.
            state.set_grows(grows, cx);
        });
    }

    /// Shows another document in place of this one.
    pub(crate) fn replace(&mut self, mut state: EditorState, cx: &mut Context<Self>) {
        state.set_commands(self.commands.clone());
        let state = cx.new(|_| state);
        self.view.update(cx, |view, cx| view.set_state(state.clone(), cx));
        self.events = Self::forward(&state, cx);
        self.folds = state.read(cx).fold_changes();
        self.state = state;
        self.sync_preset(cx);
        cx.emit(Change::Loaded);
        cx.notify();
    }
}
