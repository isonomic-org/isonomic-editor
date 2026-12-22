// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Live editing, as an app would build it: two windows, each with its
//! own replica of one document, and an agent that writes in it while
//! the people type. They meet on a channel inside the process; over a
//! network, only the transport would differ.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use isonomic_editor::live::{Agent, Link, LinkState, LocalChannel};
use isonomic_editor::model::{Position, kinds};
use isonomic_editor::theme;
use isonomic_editor::ui::component::button::Button;
use isonomic_editor::ui::component::{h_flex, v_flex};
use isonomic_editor::ui::{
    App, Context, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, Subscription, Task, Window, div,
};
use isonomic_editor::{Editor, Error, Options};

/// What the document starts with.
pub const SAMPLE: &str = "# Shared page\n\nType in either window; the other follows.\n";

/// What the agent writes, a word at a time.
pub const ANSWER: &str = "This paragraph is written a word at a time, while both of you go on typing. Undo in either window leaves it alone.";

/// The time between the agent's words.
pub const PACE: Duration = Duration::from_millis(90);

/// The document's channel, and who starts on it.
pub struct Room {
    pub first: Editor,
    pub second: Editor,
    pub agent: Agent,
    channel: LocalChannel,
    agent_link: Link,
    writing: Writing,
}

/// What the agent is writing, whichever window asked: it writes one
/// thing at a time.
type Writing = Rc<RefCell<Option<Task<()>>>>;

impl Room {
    pub fn new(cx: &mut App) -> Result<Self, Error> {
        let first = Editor::from_markdown(SAMPLE, Options::new(1), cx);
        // As a second person's app would: from the saved bytes, under a
        // replica number of its own.
        let second = Editor::open(&first.save(cx)?, Options::new(2), cx)?;
        let agent = first.agent("Agent", 3, cx)?;
        let channel = LocalChannel::new();
        let agent_link = channel.join_agent(&agent, cx);
        Ok(Self { first, second, agent, channel, agent_link, writing: Writing::default() })
    }
}

/// One window: an editor, who else is here, and how its link stands.
pub struct Pane {
    editor: Editor,
    name: &'static str,
    channel: LocalChannel,
    /// `None` while this window works offline.
    link: Option<Link>,
    agent: Agent,
    _agent_link: Link,
    writing: Writing,
    _events: Vec<Subscription>,
}

impl Pane {
    pub fn new(room: &Room, second: bool, cx: &mut Context<Self>) -> Self {
        let (editor, name) =
            if second { (room.second.clone(), "Ben") } else { (room.first.clone(), "Ada") };
        let pane = cx.entity().downgrade();
        let changed = editor.subscribe(cx, move |_, _, cx| {
            let _ = pane.update(cx, |_, cx| cx.notify());
        });
        let mut pane = Self {
            editor,
            name,
            channel: room.channel.clone(),
            link: None,
            agent: room.agent.clone(),
            _agent_link: room.agent_link.clone(),
            writing: room.writing.clone(),
            _events: vec![changed],
        };
        pane.toggle_link(cx);
        pane
    }

    pub fn editor(&self) -> &Editor {
        &self.editor
    }

    pub fn state(&self, cx: &App) -> LinkState {
        self.link.as_ref().map_or(LinkState::Closed, |link| link.state(cx))
    }

    /// Leaves the channel, or joins it again: edits made meanwhile on
    /// either side then meet.
    pub fn toggle_link(&mut self, cx: &mut Context<Self>) {
        self._events.truncate(1);
        match self.link.take() {
            Some(link) => link.close(cx),
            None => {
                let link = self.channel.join(&self.editor, self.name, cx);
                let pane = cx.entity().downgrade();
                self._events.push(link.subscribe(cx, move |_, cx| {
                    let _ = pane.update(cx, |_, cx| cx.notify());
                }));
                self.link = Some(link);
            }
        }
        cx.notify();
    }

    /// Has the agent write a paragraph at the end of the document,
    /// leaving off what it was writing.
    pub fn ask(&mut self, cx: &mut Context<Self>) {
        self.writing.take();
        let last = self.agent.document(cx).root().last().copied();
        let begun = (self.agent.insert_after(last, kinds::PARAGRAPH, "", cx))
            .and_then(|block| self.agent.begin(Position::new(block, 0), cx));
        if begun.is_err() {
            return;
        }
        let agent = self.agent.clone();
        let writing = cx.spawn(async move |_, cx| {
            for word in ANSWER.split_inclusive(' ') {
                cx.background_executor().timer(PACE).await;
                // It stops when someone removes the block it is in.
                if cx.update(|cx| agent.write(word, cx)).is_err() {
                    break;
                }
            }
            cx.update(|cx| agent.finish(cx));
        });
        *self.writing.borrow_mut() = Some(writing);
    }

    fn standing(&self, cx: &App) -> String {
        let state = match self.state(cx) {
            LinkState::Connecting => "Connecting",
            LinkState::Live => "Live",
            LinkState::Behind => "Catching up",
            _ => "Offline",
        };
        let others: Vec<String> = self.editor.peers(cx).into_iter().map(|p| p.name).collect();
        match others.as_slice() {
            [] => format!("{}: {state}", self.name),
            others => format!("{}: {state}, with {}", self.name, others.join(" and ")),
        }
    }
}

impl Render for Pane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = theme::current(cx);
        let (background, foreground, muted) =
            (theme.background, theme.foreground, theme.muted_foreground);
        let offline = self.link.is_none();
        let toolbar = h_flex()
            .gap_2()
            .child(
                Button::new("link")
                    .outline()
                    .label(if offline { "Go online" } else { "Go offline" })
                    .on_click(cx.listener(|pane, _, _, cx| pane.toggle_link(cx))),
            )
            .child(
                Button::new("ask")
                    .outline()
                    .label("Have the agent write")
                    .on_click(cx.listener(|pane, _, _, cx| pane.ask(cx))),
            )
            .child(div().text_color(muted).child(self.standing(cx)));
        v_flex()
            .size_full()
            .gap_4()
            .p_4()
            .bg(background)
            .text_color(foreground)
            .child(toolbar)
            .child(
                v_flex()
                    .id("page")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(self.editor.element(cx)),
            )
    }
}
