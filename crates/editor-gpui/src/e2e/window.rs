// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The headless test window: one or two editors in a window with the
//! real text system, and the real renderer when screenshots are asked
//! for and one starts.

use std::path::PathBuf;
use std::sync::Arc;

use ui::assets::Assets;
use ui::component::ActiveTheme as _;
use ui::{
    AnyWindowHandle, App, AppContext as _, Context, Entity, Focusable as _, HeadlessAppContext,
    IntoElement, ParentElement as _, Pixels, Render, Size, Styled as _, Window, div, px, size,
};

use super::play::{Failure, Outcome, Player};
use super::script::Scenario;
use crate::{EditorState, EditorView};

/// Where screenshots go; none are taken while it is unset.
pub const SHOTS_ENV: &str = "EDITOR_E2E_SHOTS";

/// The window's root: the editors side by side.
pub struct Host {
    pub editors: Vec<Entity<EditorView>>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .size_full()
            .flex()
            .flex_row()
            .gap_6()
            .bg(theme.background)
            .text_color(theme.foreground)
            .p_6()
            .children(
                self.editors
                    .iter()
                    .map(|editor| div().flex_1().min_w_0().h_full().child(editor.clone())),
            )
    }
}

impl Host {
    /// The editors a scenario starts with: the first from its Markdown,
    /// the second a replica of the first.
    pub fn editors(scenario: &Scenario, cx: &mut App) -> Vec<Entity<EditorView>> {
        let first = cx.new(|cx| EditorState::from_markdown(scenario.markdown, 1, cx));
        let mut states = vec![first.clone()];
        if scenario.editors > 1 {
            let saved = first.read(cx).save();
            let second = saved.ok().and_then(|bytes| EditorState::open(&bytes, 2).ok());
            states.push(match second {
                Some(second) => cx.new(|_| second),
                None => cx.new(|cx| EditorState::from_markdown("", 2, cx)),
            });
        }
        states.into_iter().map(|state| cx.new(|cx| EditorView::new(state, cx))).collect()
    }

    /// The window size for this many editors.
    pub fn size(editors: usize) -> Size<Pixels> {
        size(px(if editors > 1 { 1240. } else { 900. }), px(700.))
    }
}

/// A scenario's window, headless.
pub struct TestWindow {
    cx: HeadlessAppContext,
    window: AnyWindowHandle,
    editors: Vec<Entity<EditorView>>,
    shots: Option<PathBuf>,
    name: &'static str,
    /// The screenshots saved so far.
    pub saved: Vec<PathBuf>,
}

impl TestWindow {
    /// Opens a window for a scenario, with its editors and the first
    /// one focused.
    pub fn open(scenario: &Scenario) -> Result<Self, String> {
        let shots = std::env::var_os(SHOTS_ENV).map(PathBuf::from);
        let text = || ui::platform::current_platform(true).text_system();
        let mut cx = if shots.is_some() {
            #[cfg(all(windows, not(feature = "fast")))]
            let context = HeadlessAppContext::with_platform(
                Arc::new(ui::CosmicTextSystem::new("Segoe UI")),
                Arc::new(Assets),
                || Ok(Some(Box::new(ui::WgpuHeadlessRenderer::new()?))),
            );
            #[cfg(any(not(windows), feature = "fast"))]
            let context = HeadlessAppContext::with_platform(
                text(),
                Arc::new(Assets),
                ui::platform::current_headless_renderer,
            );
            context
        } else {
            HeadlessAppContext::with_asset_source(text(), Arc::new(Assets))
        };
        cx.update(|cx| {
            ui::init(cx);
            crate::init(cx);
        });
        let mut editors = Vec::new();
        let made = cx.open_window(Host::size(scenario.editors), |window, cx| {
            editors = Host::editors(scenario, cx);
            let focus = editors[0].read(cx).focus_handle(cx);
            window.focus(&focus, cx);
            cx.new(|_| Host { editors: editors.clone() })
        });
        let window = made.map_err(|error| format!("no window: {error}"))?.into();
        let mut this = Self { cx, window, editors, shots, name: scenario.name, saved: Vec::new() };
        this.settle();
        Ok(this)
    }

    /// Opens a window for the scenario and plays it to the end. A
    /// screenshot is saved at the end, and where it failed.
    pub fn play(scenario: Scenario) -> Result<Self, Failure> {
        let name = scenario.name;
        let mut frames = 0;
        let result = Self::play_part(scenario, &mut frames);
        if frames > 0 {
            println!("recording {name} {frames}");
        }
        result
    }

    /// Append a window to a case with several parts. Reserve its full
    /// input sequence before playback so missing frames fail verification.
    pub fn play_part(scenario: Scenario, frames: &mut usize) -> Result<Self, Failure> {
        let name = scenario.name;
        let fail = |message| Failure { scenario: name, step: 0, message };
        let mut this = Self::open(&scenario).map_err(fail)?;
        let mut player = Player::new(scenario);
        let recording = std::env::var_os("EDITOR_E2E_RECORD").is_some();
        let mut frame = *frames;
        if recording {
            *frames += player.frame_count();
        }
        loop {
            if recording {
                this.shot(&format!("frame-{frame:05}"))
                    .ok_or_else(|| fail(format!("could not save frame {frame}")))?;
                frame += 1;
            }
            let editors = this.editors.clone();
            let outcome = this
                .cx
                .update_window(this.window, |_, window, cx| player.next(&editors, window, cx));
            let outcome = outcome.unwrap_or_else(|error| {
                Err(Failure {
                    scenario: player.name,
                    step: player.step,
                    message: error.to_string(),
                })
            });
            match outcome {
                Ok(Outcome::Next) => this.settle(),
                Ok(Outcome::Pause(ms)) => {
                    for _ in 0..ms.div_ceil(16).max(1) {
                        this.settle();
                    }
                }
                Ok(Outcome::Shot(name)) => {
                    this.shot(name);
                }
                Ok(Outcome::Done) => {
                    this.shot("end");
                    return Ok(this);
                }
                Err(failure) => {
                    this.shot("failed");
                    return Err(failure);
                }
            }
        }
    }

    /// The editors, in order.
    pub fn editors(&self) -> &[Entity<EditorView>] {
        &self.editors
    }

    /// Reads something from the app.
    pub fn read<R>(&mut self, read: impl FnOnce(&[Entity<EditorView>], &mut App) -> R) -> R {
        let editors = self.editors.clone();
        self.cx.update(|cx| read(&editors, cx))
    }

    /// Runs what is pending and draws a frame, so geometry is current.
    pub fn settle(&mut self) {
        self.cx.run_until_parked();
        let _ = self.cx.update_window(self.window, |_, window, cx| window.draw(cx).clear(cx));
        self.cx.run_until_parked();
    }

    /// Saves a screenshot, if they were asked for and a renderer runs.
    pub fn shot(&mut self, name: &str) -> Option<PathBuf> {
        let dir = self.shots.clone()?;
        let _ = self.cx.update_window(self.window, |_, window, _| window.refresh());
        self.settle();
        let image = self.cx.capture_screenshot(self.window).ok()?;
        std::fs::create_dir_all(&dir).ok()?;
        let path = dir.join(format!("{}-{name}.png", self.name));
        image.save(&path).ok()?;
        self.saved.push(path.clone());
        Some(path)
    }
}
