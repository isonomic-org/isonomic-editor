// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::cell::RefCell;
use std::rc::Rc;

use ui::{App, AsyncApp, WeakEntity};

use super::{Agent, Inner, Link, Transport};
use crate::Editor;

/// A channel inside one process: editors in several windows, and
/// agents, of one document. Each frame goes to every other member on a
/// later turn of the main thread.
#[derive(Clone)]
pub struct LocalChannel {
    members: Rc<RefCell<Members>>,
    budget: usize,
}

#[derive(Default)]
struct Members {
    joined: usize,
    links: Vec<(usize, WeakEntity<Inner>)>,
}

impl Default for LocalChannel {
    fn default() -> Self {
        Self::new()
    }
}

impl LocalChannel {
    pub fn new() -> Self {
        Self { members: Rc::default(), budget: editor_store::DEFAULT_FRAME_BUDGET }
    }

    /// Makes frames no larger than `bytes`, as a network's would be.
    pub fn frame_budget(mut self, bytes: usize) -> Self {
        self.budget = bytes;
        self
    }

    /// Joins an editor; see [`Editor::link`].
    pub fn join(&self, editor: &Editor, name: &str, cx: &mut App) -> Link {
        let (id, member) = self.member(cx);
        self.add(id, editor.link(member, name, cx))
    }

    /// Joins an agent; see [`Agent::link`].
    pub fn join_agent(&self, agent: &Agent, cx: &mut App) -> Link {
        let (id, member) = self.member(cx);
        self.add(id, agent.link(member, cx))
    }

    fn member(&self, cx: &App) -> (usize, Member) {
        let mut members = self.members.borrow_mut();
        members.joined += 1;
        let id = members.joined;
        (id, Member { id, channel: self.clone(), app: cx.to_async() })
    }

    fn add(&self, id: usize, link: Link) -> Link {
        let mut members = self.members.borrow_mut();
        members.links.retain(|(_, link)| link.upgrade().is_some());
        members.links.push((id, link.inner.downgrade()));
        link
    }
}

struct Member {
    id: usize,
    channel: LocalChannel,
    app: AsyncApp,
}

impl Transport for Member {
    fn send(&self, frame: Vec<u8>) {
        let (id, members) = (self.id, self.channel.members.clone());
        let deliver = async move |cx: &mut AsyncApp| {
            let links = members.borrow().links.clone();
            for (_, link) in links.iter().filter(|(to, _)| *to != id) {
                let _ = link.update(cx, |link, cx| link.receive(&frame, cx));
            }
        };
        self.app.spawn(deliver).detach();
    }

    fn frame_budget(&self) -> usize {
        self.channel.budget
    }
}
