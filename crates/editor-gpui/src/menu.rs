// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The insert menu: typing the trigger in a block of text opens a list
//! of block types under the caret, filtered by what is typed next.

use editor_blocks::MenuEntry;
use editor_commands as cmd;
use editor_model::{Position, kinds};
use ui::base::text::editor_host::Caret;
use ui::base::{PressableExt as _, TestSupportExt as _};
use ui::component::{ActiveTheme as _, PressTintExt as _, ThemeStyled as _};
use ui::prelude::FluentBuilder as _;
use ui::{
    Anchor, AnyElement, Bounds, Context, InteractiveElement as _, IntoElement as _, MouseButton,
    ParentElement as _, Pixels, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    Window, anchored, canvas, deferred, div, point, rems,
};

use crate::host::{Pick, TemplateHit};
use crate::state::{EditorEvent, EditorState};
use crate::templates::TEMPLATE_GROUP;
use crate::view::EditorView;

/// The narrowest the menu is drawn, in rems.
pub(crate) const MENU_REMS: f32 = 14.;
/// The gap between the caret's line and the menu, in rems.
pub(crate) const GAP_REMS: f32 = 0.25;
/// The space above and below each row's text together, in rems.
const ROW_PADDING_REMS: f32 = 0.5;

/// The open insert menu.
#[derive(Clone, Debug, PartialEq)]
pub struct InsertMenu {
    /// Where the trigger character sits.
    pub from: Position,
    /// What matches the text typed after it, best first.
    pub entries: Vec<MenuEntry>,
    /// The host's templates that match it, under the entries (B51).
    pub templates: Vec<TemplateHit>,
    /// The row Enter would choose, counted through both.
    pub selected: usize,
    /// All the host's templates, once it has answered.
    pub(crate) known: Vec<TemplateHit>,
    /// The question to the host whose answer the menu takes, and whether
    /// it is still to come: until then a menu with no rows is kept, but
    /// not shown.
    pub(crate) asked: u64,
    pub(crate) waiting: bool,
}

impl InsertMenu {
    /// The headers the menu shows, in order: one per group of rows.
    pub fn groups(&self) -> Vec<&'static str> {
        let mut groups: Vec<&'static str> = Vec::new();
        for entry in &self.entries {
            if groups.last() != Some(&entry.header()) {
                groups.push(entry.header());
            }
        }
        if !self.templates.is_empty() {
            groups.push(TEMPLATE_GROUP);
        }
        groups
    }

    /// Every row's title with the header it is under, in order.
    fn rows(&self) -> impl Iterator<Item = (SharedString, &'static str)> {
        let entries = self.entries.iter().map(|entry| (entry.title.into(), entry.header()));
        let title = |hit: &TemplateHit| (hit.title.clone().into(), TEMPLATE_GROUP);
        entries.chain(self.templates.iter().map(title))
    }

    fn len(&self) -> usize {
        self.entries.len() + self.templates.len()
    }
}

impl EditorState {
    /// The open insert menu, when it has something to choose.
    pub fn insert_menu(&self) -> Option<&InsertMenu> {
        self.menu.as_ref().filter(|menu| menu.len() > 0)
    }

    /// Call after text is typed: opens the menu if that text was the
    /// trigger in a place that takes it.
    pub(crate) fn open_menu_if_triggered(&mut self, typed: &str, cx: &mut Context<Self>) {
        if self.menu.is_some() || !typed.ends_with(cmd::MENU_TRIGGER) {
            return;
        }
        if let Some(from) = cmd::menu_trigger(&self.snapshot(), self.selection()) {
            let entries = self.offered(self.specs.search(""));
            self.announce(format!("Insert menu, {} choices", entries.len()));
            self.mention_asks += 1;
            let (asked, waiting) = (self.mention_asks, self.has_host);
            self.menu = Some(InsertMenu {
                from,
                entries,
                templates: Vec::new(),
                selected: 0,
                known: Vec::new(),
                asked,
                waiting,
            });
            if waiting {
                cx.emit(EditorEvent::Templates { asked });
            }
            cx.notify();
        }
    }

    /// Call after any change: narrows the menu to what is now typed
    /// after the trigger, or closes it when that is nothing it knows.
    pub(crate) fn follow_menu(&mut self) {
        let Some(from) = self.menu.as_ref().map(|menu| menu.from) else { return };
        let doc = self.store.snapshot();
        let Some(query) = cmd::menu_query(&doc, &self.selection, from) else {
            self.menu = None;
            return;
        };
        let entries = self.offered(self.specs.search(&query));
        let Some(menu) = &mut self.menu else { return };
        menu.entries = entries;
        menu.find_templates(&query);
        if menu.len() == 0 && !menu.waiting {
            self.menu = None;
        } else {
            menu.selected = menu.selected.min(menu.len().saturating_sub(1));
        }
    }

    /// Moves the menu's selection down or up, around the ends.
    pub fn step_menu(&mut self, down: bool, cx: &mut Context<Self>) {
        if let Some(menu) = &mut self.menu {
            let count = menu.len().max(1);
            menu.selected = (menu.selected + if down { 1 } else { count - 1 }) % count;
            cx.notify();
        }
    }

    pub fn close_menu(&mut self, cx: &mut Context<Self>) {
        if self.menu.take().is_some() {
            cx.notify();
        }
    }

    /// Applies an entry of the open menu, the selected one by default.
    pub fn choose_menu_entry(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        let Some(menu) = self.menu.take() else { return };
        let index = index.unwrap_or(menu.selected);
        let Some(entry) = menu.entries.get(index) else {
            let hit = index.checked_sub(menu.entries.len()).and_then(|at| menu.templates.get(at));
            if let Some(hit) = hit {
                self.choose_template(&menu, hit.id.clone(), cx);
            }
            return;
        };
        let doc = self.snapshot();
        let tx = cmd::choose_menu_entry(
            &doc,
            &self.selection,
            menu.from,
            entry.kind,
            &entry.props,
            self.store.ids(),
        );
        // An image or file row makes the block empty, as one step, then
        // asks the host to choose what goes in it.
        let what = match entry.kind {
            kinds::IMAGE => Some(Pick::Image),
            kinds::FILE => Some(Pick::File),
            _ => None,
        };
        let embed = entry.kind == kinds::EMBED;
        let button = entry.kind == kinds::BUTTON;
        let asks = what.is_some() || embed || button || entry.kind == kinds::BOOKMARK;
        let made = asks.then(|| tx.as_ref().and_then(|tx| made_block(tx, entry.kind))).flatten();
        if self.run(tx, cx)
            && let Some(block) = made
        {
            cx.emit(match what {
                Some(what) => EditorEvent::Choose { block, what },
                None if button => EditorEvent::Press { block },
                None if embed => EditorEvent::ChooseEmbed { block },
                None => EditorEvent::Address { block },
            });
        }
        cx.notify();
    }
}

/// The block of `kind` a transaction inserts or turns into that type.
fn made_block(tx: &editor_model::Transaction, kind: &str) -> Option<editor_model::BlockId> {
    tx.ops.iter().find_map(|op| match op {
        editor_model::Op::InsertBlock { block, .. } if block.kind.is(kind) => Some(block.id),
        editor_model::Op::SetKind { id, kind: to } if to.is(kind) => Some(*id),
        _ => None,
    })
}

impl EditorView {
    /// Where the open insert menu was drawn in the last frame.
    pub fn menu_bounds(&self) -> Option<Bounds<Pixels>> {
        self.menu_drawn.get()
    }

    /// The open menu as an element floating by the trigger. Nothing
    /// when the menu is closed or its block is not drawn.
    pub(crate) fn render_menu(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        self.menu_drawn.set(None);
        if let Some(mentions) = self.render_mentions(window, cx) {
            return Some(mentions);
        }
        let drawn = self.menu_drawn.clone();
        let menu = self.state.read(cx).insert_menu()?.clone();
        let (over, under) = {
            let frame = self.frame.borrow();
            let leaf = frame.leaves.get(&self.keys.borrow().get(menu.from.block)?)?;
            let at = leaf.position_for_caret(Caret::new(menu.from.offset.min(leaf.len())));
            (at, at + point(ui::px(0.), leaf.caret_height()))
        };
        // Under the caret when it fits there, above it when it does not.
        let rows = (menu.len() + menu.groups().len()) as f32;
        let tall = (window.line_height() + window.rem_size() * ROW_PADDING_REMS) * rows
            + window.rem_size() * ROW_PADDING_REMS * 2.;
        let below = under.y + tall <= window.viewport_size().height;
        let gap = point(ui::px(0.), window.rem_size() * GAP_REMS);
        let (corner, at) =
            if below { (Anchor::TopLeft, under + gap) } else { (Anchor::BottomLeft, over - gap) };
        let theme = cx.theme();
        let (active, muted) = (theme.list_active, theme.muted_foreground);
        let header = |group: &'static str| {
            div().px_3().py_1().text_xs().text_color(muted).child(group).into_any_element()
        };
        let mut rows = Vec::with_capacity(menu.len() * 2);
        let mut under = None;
        for (index, (title, group)) in menu.rows().enumerate() {
            // A header before the first row of each group.
            if under.replace(group) != Some(group) {
                rows.push(header(group));
            }
            let on = index == menu.selected;
            let row = div()
                .id(("insert-menu-entry", index))
                // A menu item; the selected one is what assistive
                // technology follows while the text keeps the keyboard.
                .role(Role::MenuItem)
                .aria_label(title.clone())
                .aria_selected(on)
                .when(on, |row| row.aria_active_descendant())
                .px_3()
                .py_1()
                .when_selected(index == menu.selected, active)
                // A row is pressed to insert it: the hand, and a tint
                // while hovered or held unless it is already selected.
                .pressable(true)
                .when(index != menu.selected, |row| row.press_tint(cx))
                .child(title)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.state.update(cx, |state, cx| state.choose_menu_entry(Some(index), cx));
                    }),
                )
                .test_support();
            rows.push(row.into_any_element());
        }
        let list = div()
            .id("insert-menu")
            .role(Role::Menu)
            .aria_label("Insert")
            .occlude()
            .cursor_default()
            .popover_style(cx)
            .min_w(rems(MENU_REMS))
            .py_1()
            .flex()
            .flex_col()
            .children(rows)
            .child(
                // Notes where the menu ended up, for tests and for hosts.
                canvas(move |bounds, _, _| drawn.set(Some(bounds)), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            )
            .test_support();
        let floating = anchored().anchor(corner).position(at).snap_to_window().child(list);
        Some(deferred(floating).into_any_element())
    }
}

/// A background for the selected row only.
trait WhenSelected: Sized {
    fn when_selected(self, selected: bool, color: ui::Hsla) -> Self;
}

impl<T: ui::Styled> WhenSelected for T {
    fn when_selected(self, selected: bool, color: ui::Hsla) -> Self {
        if selected { self.bg(color) } else { self }
    }
}
