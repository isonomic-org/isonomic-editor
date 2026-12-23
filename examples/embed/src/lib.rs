// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A small app that embeds the editor, as an app would: through
//! `isonomic_editor` alone.
//!
//! Two editors show replicas of one document side by side. Each
//! forwards its edits to the other, so typing on either side shows on
//! both. Save writes the document to a file and Load reads it back into
//! both; Tick line puts a tick before the line with the caret, an edit
//! the app makes itself; the right-hand replica can be made read-only,
//! and the theme switched between light and dark. The document also
//! holds a block of the demo's own type, a rating drawn by the demo's
//! view (`rating`), and an embed of a tally the demo keeps itself
//! (`tally`).

use std::path::PathBuf;

pub mod rating;
pub mod tally;

use isonomic_editor::model::Selection;
use isonomic_editor::theme::{self, Appearance};
use isonomic_editor::ui::component::button::Button;
use isonomic_editor::ui::component::{h_flex, v_flex};
use isonomic_editor::ui::{
    App, Context, InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
};
use isonomic_editor::{Change, Command, Editor, Mark, Options};

/// What [`Demo::tick`] puts at the start of a line.
pub const TICK: &str = "\u{2714} ";

/// What a new document holds.
pub const SAMPLE: &str = concat!(
    "# Shared notes\n\nType on either side; the other side follows.\n\n",
    "- [ ] Save, then change something, then Load\n- [ ] Make the right side read-only\n\n",
    "How useful is this? Press a star:\n\n",
    "```isonomic:demo.rating\n",
    r#"{"children":[],"content":null,"id":"5a3f0c2e9b7d41e8a6c4f1b2d3e5a7c9","props":{"stars":3},"tunes":{},"type":"demo.rating"}"#,
    "\n```\n\nThis tally is kept by the app, not by the document:\n\n",
    "```isonomic:embed\n",
    r#"{"children":[],"content":null,"id":"6b4a1d3fac8e52f9b7d5a2c3e4f6b8da","props":{"engine":"tally","reference":"Visitors","title":"Visitors"},"tunes":{},"type":"embed"}"#,
    "\n```\n",
);

pub struct Demo {
    left: Editor,
    right: Editor,
    path: PathBuf,
    status: SharedString,
    /// The next replica number to give out. Each load gives both
    /// editors new ones, so no number edits two histories.
    next_replica: u64,
    _sync: [Subscription; 2],
}

impl Demo {
    /// Opens the document saved at `path`, or a new one when there is
    /// none or it cannot be read.
    pub fn new(path: PathBuf, cx: &mut Context<Self>) -> Self {
        // The demo's own block type; without it, a rating would show as
        // an unknown block and the rest would work as before.
        let options = |replica| match rating::extensions() {
            Ok(extensions) => Options::new(replica).extensions(extensions),
            Err(_) => Options::new(replica),
        };
        let saved = std::fs::read(&path).ok();
        let opened = saved.as_deref().and_then(|bytes| Editor::open(bytes, options(1), cx).ok());
        let status = match (&saved, &opened) {
            (Some(_), Some(_)) => format!("Opened {}", path.display()),
            (Some(_), None) => {
                format!("{} is not a saved document; started a new one", path.display())
            }
            (None, _) => "New document".to_owned(),
        };
        let left = opened.unwrap_or_else(|| Editor::from_markdown(SAMPLE, options(1), cx));
        // The second replica starts from the first one's bytes, as a
        // second device or a second user would.
        let right = left
            .save(cx)
            .and_then(|bytes| Editor::open(&bytes, options(2), cx))
            .unwrap_or_else(|_| Editor::new(options(2), cx));
        let _sync = [forward(&left, &right, cx), forward(&right, &left, cx)];
        Self { left, right, path, status: status.into(), next_replica: 3, _sync }
    }

    pub fn left(&self) -> &Editor {
        &self.left
    }

    pub fn right(&self) -> &Editor {
        &self.right
    }

    pub fn status(&self) -> &str {
        &self.status
    }

    /// Writes the left replica's document to the file.
    pub fn save(&mut self, cx: &mut Context<Self>) {
        let written = self.left.save(cx).map_err(|error| error.to_string()).and_then(|bytes| {
            std::fs::write(&self.path, &bytes).map_err(|error| error.to_string())?;
            Ok(bytes.len())
        });
        self.status = match written {
            Ok(bytes) => format!("Saved {bytes} bytes to {}", self.path.display()),
            Err(error) => format!("Not saved: {error}"),
        }
        .into();
        cx.notify();
    }

    /// Reads the file back into both editors.
    pub fn load(&mut self, cx: &mut Context<Self>) {
        let bytes = match std::fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.status = format!("Not loaded: {error}").into();
                cx.notify();
                return;
            }
        };
        let (one, two) = (self.next_replica, self.next_replica + 1);
        self.next_replica += 2;
        let loaded =
            self.left.load(&bytes, one, cx).and_then(|()| self.right.load(&bytes, two, cx));
        self.status = match loaded {
            Ok(()) => format!("Loaded {}", self.path.display()),
            Err(error) => format!("Not loaded: {error}"),
        }
        .into();
        cx.notify();
    }

    /// Puts a tick at the start of the left replica's line with the
    /// caret, through the app's own edit: the caret stays on its text,
    /// so typing goes on where it was.
    pub fn tick(&mut self, cx: &mut Context<Self>) {
        let doc = self.left.document(cx);
        let block = match self.left.selection(cx) {
            Selection::Text { head, .. } => Some(head.block),
            _ => doc.flat().first().copied(),
        };
        if let Some(block) = block {
            let with = TICK.to_owned();
            self.left.run(Command::ReplaceText { block, range: 0..0, with }, cx);
        }
    }

    pub fn toggle_read_only(&mut self, cx: &mut Context<Self>) {
        let read_only = !self.right.is_read_only(cx);
        self.right.set_read_only(read_only, cx);
        cx.notify();
    }

    pub fn toggle_dark(&mut self, cx: &mut Context<Self>) {
        let dark = !theme::appearance(cx).is_dark();
        theme::set_appearance(if dark { Appearance::Dark } else { Appearance::Light }, cx);
    }
}

/// Sends what `from` edits to `to`. Merges are not sent on, so the two
/// do not echo each other.
fn forward(from: &Editor, to: &Editor, cx: &mut App) -> Subscription {
    let to = to.clone();
    from.subscribe(cx, move |from, change, cx| {
        if *change == Change::Edited {
            let updates = from.updates_since(&to.version(cx), cx);
            if let Ok(updates) = updates {
                // Updates from a replica of the same document always
                // merge; were one refused, the next edit would carry it.
                let _ = to.apply_update(&updates, cx);
            }
        }
    })
}

fn button(
    id: &'static str,
    label: &'static str,
    cx: &mut Context<Demo>,
    act: impl Fn(&mut Demo, &mut Context<Demo>) + 'static,
) -> Button {
    Button::new(id)
        .outline()
        .label(label)
        .on_click(cx.listener(move |demo, _, _, cx| act(demo, cx)))
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = theme::current(cx);
        let (background, foreground, muted, border) =
            (theme.background, theme.foreground, theme.muted_foreground, theme.border);
        let right_label =
            if self.right.is_read_only(cx) { "Replica 2, read-only" } else { "Replica 2" };
        let toolbar = h_flex()
            .gap_2()
            .child(button("bold", "Bold", cx, |demo, cx| {
                demo.left.run(Command::ToggleMark(Mark::Bold), cx);
            }))
            .child(button("undo", "Undo", cx, |demo, cx| {
                demo.left.run(Command::Undo, cx);
            }))
            .child(button("redo", "Redo", cx, |demo, cx| {
                demo.left.run(Command::Redo, cx);
            }))
            .child(button("tick", "Tick line", cx, Demo::tick))
            .child(button("save", "Save", cx, Demo::save))
            .child(button("load", "Load", cx, Demo::load))
            .child(button("read-only", "Read-only", cx, Demo::toggle_read_only))
            .child(button("dark", "Light or dark", cx, Demo::toggle_dark))
            .child(div().text_color(muted).child(self.status.clone()));
        let column = |id: &'static str, label: &'static str, editor: &Editor, cx: &App| {
            v_flex()
                .id(id)
                .flex_1()
                .h_full()
                .gap_2()
                .p_4()
                .border_1()
                .border_color(border)
                .overflow_y_scroll()
                .child(div().text_color(muted).child(label))
                .child(editor.element(cx))
        };
        v_flex()
            .size_full()
            .gap_4()
            .p_4()
            .bg(background)
            .text_color(foreground)
            .child(toolbar)
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .gap_4()
                    .child(column("left", "Replica 1", &self.left, cx))
                    .child(column("right", right_label, &self.right, cx)),
            )
    }
}
