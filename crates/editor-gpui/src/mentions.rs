// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The mention menu (B29). Typing `@` opens it; each change of the
//! query asks the host, when there is one, once per mention kind, and
//! drops the searches before it. The menu offers dates itself, with or
//! without a host. Choosing a hit puts an inline atom with its kind, ID
//! and label in place of the query.

use editor_commands as cmd;
use editor_model::Position;
use ui::base::PressableExt as _;
use ui::component::{ActiveTheme as _, PressTintExt as _, ThemeStyled as _};
use ui::prelude::FluentBuilder as _;
use ui::{
    AnyElement, Context, InteractiveElement as _, IntoElement as _, MouseButton,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window, anchored, deferred,
    div, point, rems,
};

use crate::host::MentionHit;
use crate::state::{EditorEvent, EditorState};
use crate::view::EditorView;

/// The longest detail a hit shows, cut on a grapheme boundary (B27).
pub const MOST_DETAIL_BYTES: usize = 512;

/// The longest icon name a hit may give; a longer one is dropped.
pub const MOST_ICON_BYTES: usize = 64;

/// The most hits the menu shows, of all kinds together (B27); the rest
/// are dropped.
pub const MOST_HITS: usize = 50;

/// The mention kind of a page: what the page-link picker asks for.
pub const PAGE_KIND: &str = "page";

/// The mention kinds every editor asks for, with their group titles.
pub const STANDARD_MENTION_KINDS: [(&str, &str); 3] =
    [("user", "People"), ("page", "Pages"), ("date", "Dates")];

/// The open mention menu: where its `@` is, what follows it, and what
/// the host answered for that.
#[derive(Clone, Debug, PartialEq)]
pub struct MentionMenu {
    pub from: Position,
    pub query: String,
    pub hits: Vec<MentionHit>,
    pub selected: usize,
    /// The search whose answer the menu takes.
    pub(crate) asked: u64,
    /// Whether the person moved the selection, which then stays on its
    /// hit when more hits come in.
    pub(crate) moved: bool,
    /// Whether it is the page-link picker, opened by `[[`: held to
    /// pages, with no dates of its own.
    pub(crate) pages: bool,
}

impl MentionMenu {
    /// The search whose answer the menu takes.
    pub fn asked(&self) -> u64 {
        self.asked
    }

    /// Whether it is the page-link picker, opened by `[[` and held to
    /// pages.
    pub fn is_page_links(&self) -> bool {
        self.pages
    }
}

impl EditorState {
    pub fn mention_menu(&self) -> Option<&MentionMenu> {
        self.mention.as_ref()
    }

    /// Whether the mention menu is open with something to choose.
    pub fn mention_shown(&self) -> bool {
        self.mention.as_ref().is_some_and(|menu| !menu.hits.is_empty())
    }

    fn ask(&mut self, query: String, cx: &mut Context<Self>) -> u64 {
        self.mention_asks += 1;
        let asked = self.mention_asks;
        cx.emit(EditorEvent::MentionQuery { query, asked });
        asked
    }

    /// After text is typed: opens the menu when it was `@` in a place
    /// that takes it, or the page-link picker when it ended `[[`.
    pub(crate) fn open_mention_if_triggered(&mut self, typed: &str, cx: &mut Context<Self>) {
        if self.mention.is_some() || self.insert_menu().is_some() {
            return;
        }
        let doc = self.snapshot();
        let from = match typed.chars().next_back() {
            Some(cmd::MENTION_TRIGGER) => {
                cmd::mention_trigger(&doc, &self.selection).zip(Some(false))
            }
            Some('[') => cmd::page_link_trigger(&doc, &self.selection).zip(Some(true)),
            _ => None,
        };
        if let Some((from, pages)) = from {
            // The menu is set before asking, so the search knows its kind.
            self.mention = Some(MentionMenu {
                from,
                query: String::new(),
                hits: Vec::new(),
                selected: 0,
                asked: 0,
                moved: false,
                pages,
            });
            let asked = self.ask(String::new(), cx);
            if let Some(menu) = &mut self.mention {
                menu.asked = asked;
            }
        }
    }

    /// After any change: follows what is typed after the `@` (or the
    /// `[[`), asking again when it changed, or closes the menu.
    pub(crate) fn follow_mention(&mut self, cx: &mut Context<Self>) {
        let Some((from, pages)) = self.mention.as_ref().map(|menu| (menu.from, menu.pages)) else {
            return;
        };
        let doc = self.store.snapshot();
        let query = match pages {
            true => cmd::page_link_query(&doc, &self.selection, from),
            false => cmd::mention_query(&doc, &self.selection, from),
        };
        match query {
            None => self.mention = None,
            Some(query) if self.mention.as_ref().is_some_and(|menu| menu.query != query) => {
                let asked = self.ask(query.clone(), cx);
                if let Some(menu) = &mut self.mention {
                    *menu = MentionMenu {
                        from,
                        query,
                        hits: Vec::new(),
                        selected: 0,
                        asked,
                        moved: false,
                        pages,
                    };
                }
            }
            Some(_) => {}
        }
    }

    /// The hits for search `asked`: the menu's own dates at once, then
    /// with the host's answer. An answer to a search that was replaced,
    /// or to a menu that closed, is dropped: `false`.
    pub fn set_mention_hits(
        &mut self,
        asked: u64,
        hits: Vec<MentionHit>,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(menu) = self.mention.as_mut().filter(|menu| menu.asked == asked) else {
            return false;
        };
        // A hit the person moved to stays chosen when more come in for
        // the same search.
        let held = menu.hits.get(menu.selected).filter(|_| menu.moved);
        let held = held.map(|hit| (hit.kind.clone(), hit.id.clone()));
        // An ID is the host's to read back: one that is empty or past the
        // limit of a reference is dropped.
        let fits = |hit: &MentionHit| {
            !hit.id.is_empty() && hit.id.len() <= editor_blocks::media::MOST_REFERENCE_BYTES
        };
        menu.hits = hits.into_iter().filter(fits).take(MOST_HITS).collect();
        for hit in &mut menu.hits {
            hit.label = cmd::cut_to(&hit.label, cmd::MOST_LABEL_BYTES);
            hit.detail = hit.detail.take().map(|d| cmd::cut_to(&d, MOST_DETAIL_BYTES));
            hit.icon = hit.icon.take().filter(|icon| icon.len() <= MOST_ICON_BYTES);
        }
        let kept = held.and_then(|(kind, id)| {
            menu.hits.iter().position(|hit| hit.kind == kind && hit.id == id)
        });
        menu.selected = kept.unwrap_or(0);
        cx.notify();
        true
    }

    pub fn step_mention(&mut self, down: bool, cx: &mut Context<Self>) {
        if let Some(menu) = &mut self.mention {
            let count = menu.hits.len().max(1);
            menu.selected = (menu.selected + if down { 1 } else { count - 1 }) % count;
            menu.moved = true;
            cx.notify();
        }
    }

    pub fn close_mention(&mut self, cx: &mut Context<Self>) {
        if self.mention.take().is_some() {
            cx.notify();
        }
    }

    /// Puts hit `index`, the selected one by default, in place of the
    /// `@` (or the `[[`) and the query, as one undo step.
    pub fn choose_mention(&mut self, index: Option<usize>, cx: &mut Context<Self>) -> bool {
        let Some(menu) = self.mention.take() else { return false };
        let Some(hit) = menu.hits.get(index.unwrap_or(menu.selected)) else { return false };
        let atom = cmd::mention_atom(&hit.kind, &hit.id, &hit.label);
        let insert = if menu.pages { cmd::insert_page_link } else { cmd::insert_mention };
        let tx = insert(&self.snapshot(), &self.selection, menu.from, atom);
        let done = self.run(tx, cx);
        cx.notify();
        done
    }
}

impl EditorView {
    /// The mention kinds this editor asks for, with their group titles:
    /// the standard ones, then the host's.
    fn mention_kinds(&self) -> Vec<(String, String)> {
        let standard = STANDARD_MENTION_KINDS.iter().map(|(k, t)| ((*k).into(), (*t).into()));
        let app = self.custom.host.iter().flat_map(|host| host.mention_kinds().iter().cloned());
        standard.chain(app).collect()
    }

    /// Asks the host for `query` in every kind, or only for pages in the
    /// page-link picker; the searches before it are dropped, and with
    /// them their futures. The menu's own dates come first among the
    /// dates (the picker has none); with no host they are all it offers.
    pub(crate) fn search_mentions(&mut self, query: &str, asked: u64, cx: &mut Context<Self>) {
        let state = self.state.read(cx).mention_menu();
        let pages = state.is_some_and(|menu| menu.asked == asked && menu.pages);
        // The page-link picker offers pages only: no dates of its own.
        let today = self.custom.views.calendar.today();
        let own = if pages { Vec::new() } else { crate::mention_dates::date_hits(query, today) };
        // The menu's own dates are shown at once, before any host answers.
        let shown = own.clone();
        self.state.update(cx, |state, cx| state.set_mention_hits(asked, shown, cx));
        let Some(host) = self.custom.host.clone() else { return };
        let mut own = Some(own);
        let mut searches: Vec<_> = self
            .mention_kinds()
            .into_iter()
            .filter(|(kind, _)| !pages || kind == PAGE_KIND)
            .map(|(kind, _)| (kind.clone(), Some(host.search_mentions(&kind, query)), Vec::new()))
            .collect();
        let task = cx.spawn(async move |this, cx| {
            // All kinds are awaited together: one slow kind holds back
            // only its own hits' place, not the others' asking.
            std::future::poll_fn(|task| {
                for (_, search, found) in searches.iter_mut() {
                    if let Some(running) = search.as_mut()
                        && let std::task::Poll::Ready(hits) = running.as_mut().poll(task)
                    {
                        *found = hits;
                        *search = None;
                    }
                }
                match searches.iter().all(|(_, search, _)| search.is_none()) {
                    true => std::task::Poll::Ready(()),
                    false => std::task::Poll::Pending,
                }
            })
            .await;
            // A hit is held to the kind it was asked for. The menu's own
            // dates go into the `date` kind's place, which the standard
            // kinds always hold.
            let hits: Vec<MentionHit> = searches
                .into_iter()
                .flat_map(|(kind, _, found)| {
                    let first = match kind == editor_model::DATE_KIND {
                        true => own.take().unwrap_or_default(),
                        false => Vec::new(),
                    };
                    // A host's date that is one of the menu's own is shown once.
                    let ours: Vec<String> = first.iter().map(|hit| hit.id.clone()).collect();
                    let date = kind == editor_model::DATE_KIND;
                    let found =
                        found.into_iter().filter(move |hit| !date || !ours.contains(&hit.id));
                    let found = found.map(move |mut hit| {
                        hit.kind = kind.clone();
                        hit
                    });
                    first.into_iter().chain(found).collect::<Vec<_>>()
                })
                .collect();
            let _ = this.update(cx, |this, cx| {
                this.state.update(cx, |state, cx| state.set_mention_hits(asked, hits, cx))
            });
        });
        // The search before it is let go outside the borrow.
        let replaced = self.custom.media.borrow_mut().search.replace(task);
        drop(replaced);
    }

    /// Lets go of the search under way once the menu has closed.
    pub(crate) fn drop_closed_search(&mut self, cx: &mut Context<Self>) {
        if self.state.read(cx).mention_menu().is_none() {
            let closed = self.custom.media.borrow_mut().search.take();
            drop(closed);
        }
    }

    /// The mention drawn at `at`, as its kind and ID.
    pub fn mention_at(&self, at: ui::Point<ui::Pixels>, cx: &ui::App) -> Option<(String, String)> {
        let frame = self.frame.borrow();
        let (key, id) = frame.order.iter().find(|(key, _)| {
            frame.leaves.get(key).is_some_and(|leaf| leaf.atom_at(at).is_some())
        })?;
        let range = frame.leaves.get(key)?.atom_at(at)?;
        let doc = self.state.read(cx).snapshot();
        let editor_model::Content::Inline(text) = &doc.get(*id)?.content else { return None };
        let atom = text.spans().find(|(span, _)| span.start == range.start)?.1.atom.clone()?;
        let (kind, id, _) = cmd::mention_of(&atom)?;
        Some((kind.to_owned(), id.to_owned()))
    }

    /// A press on a mention opens it through the host. `false`, so the
    /// press places the caret, when there is no mention there, no host,
    /// or the host does not open it.
    pub(crate) fn open_mention_at(
        &mut self,
        at: ui::Point<ui::Pixels>,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(host) = self.custom.host.clone() else { return false };
        let Some((kind, id)) = self.mention_at(at, cx) else { return false };
        host.open_mention(&kind, &id, cx)
    }

    /// The mention menu as an element floating under its `@`, grouped
    /// by kind. Nothing when it is closed or has no hits.
    pub(crate) fn render_mentions(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let menu = self.state.read(cx).mention_menu().filter(|menu| !menu.hits.is_empty())?.clone();
        let under = {
            let frame = self.frame.borrow();
            let leaf = frame.leaves.get(&self.keys.borrow().get(menu.from.block)?)?;
            let caret = ui::base::text::editor_host::Caret::new(menu.from.offset.min(leaf.len()));
            leaf.position_for_caret(caret) + point(ui::px(0.), leaf.caret_height())
        };
        let gap = point(ui::px(0.), window.rem_size() * crate::menu::GAP_REMS);
        let theme = cx.theme();
        let (active, muted) = (theme.list_active, theme.muted_foreground);
        let titles = self.mention_kinds();
        let mut list = div()
            .id("mention-menu")
            .occlude()
            .cursor_default()
            .popover_style(cx)
            .min_w(rems(crate::menu::MENU_REMS))
            .py_1()
            .flex()
            .flex_col();
        let mut group: Option<&str> = None;
        for (index, hit) in menu.hits.iter().enumerate() {
            if group != Some(hit.kind.as_str()) {
                group = Some(hit.kind.as_str());
                let title = titles.iter().find(|(kind, _)| *kind == hit.kind);
                let title = title.map_or(hit.kind.clone(), |(_, title)| title.clone());
                list = list.child(div().px_3().py_1().text_xs().text_color(muted).child(title));
            }
            let selected = index == menu.selected;
            list = list.child(
                div()
                    .id(("mention-hit", index))
                    .px_3()
                    .py_1()
                    .flex()
                    .gap_2()
                    .when(selected, |row| row.bg(active))
                    .pressable(true)
                    .when(!selected, |row| row.press_tint(cx))
                    .child(hit.label.clone())
                    .children(
                        hit.detail.clone().map(|detail| div().text_color(muted).child(detail)),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.state
                                .update(cx, |state, cx| state.choose_mention(Some(index), cx));
                        }),
                    )
                    .on_click(|_, _, _| {}),
            );
        }
        let floating = anchored().position(under + gap).snap_to_window().child(list);
        Some(deferred(floating).into_any_element())
    }
}
