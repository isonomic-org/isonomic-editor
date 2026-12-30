// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Plays a scenario one input at a time into a window, whatever runs
//! the window: the headless [`super::TestWindow`] draws a frame after
//! each input, the windowed player waits for the platform to.

use std::collections::{HashSet, VecDeque};
use std::fmt;

use editor_model::BlockId;
use ui::{
    App, ClipboardItem, Entity, EntityInputHandler as _, Focusable as _, KeyUpEvent, Keystroke,
    Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, OperatingSystem,
    PlatformInput, Point, ScrollDelta, ScrollEvent, Window, point, px,
};

use super::check;
use super::script::{Check, HostCall, Scenario, Step, Target, ViewCall};
use crate::{EditorView, Preset};

/// Why a scenario stopped.
#[derive(Debug, Clone)]
pub struct Failure {
    pub scenario: &'static str,
    /// The step that failed, counted from 0.
    pub step: usize,
    pub message: String,
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}, step {}: {}", self.scenario, self.step, self.message)
    }
}

/// What the host should do after an input.
pub enum Outcome {
    /// Draw a frame, then go on.
    Next,
    /// Save a screenshot under this name.
    Shot(&'static str),
    /// Wait this many milliseconds in a window that is watched.
    Pause(u64),
    /// Nothing is left.
    Done,
}

/// Where a pointer input goes: a target, or part of the way from one
/// target to another.
enum Where {
    At(Target),
    /// Where the pointer last went.
    Last,
    /// Part of the way from where the button went down to a target.
    Toward(Target, f32),
}

enum Input {
    Key(String),
    Char(char),
    Mark(String),
    Commit(String),
    Unmark,
    Down(Where, usize, Modifiers),
    Move(Where, bool),
    Up(Where, usize, Modifiers),
    Wheel(f32),
    Clipboard(String),
    Sync,
    Focus(usize),
    Preset(Preset),
    Pause(u64),
    Shot(&'static str),
    Host(HostCall),
    View(ViewCall),
    Remember,
    Expect(Check),
}

/// What [`Step::Remember`] keeps.
#[derive(Default)]
pub(crate) struct Memory {
    pub ids: Vec<BlockId>,
    pub revs: Vec<(BlockId, u64)>,
    /// Every ID seen at any remember before the last.
    pub seen_before: HashSet<BlockId>,
}

/// A scenario turned into single inputs, and how far it has got.
pub struct Player {
    pub name: &'static str,
    queue: VecDeque<(usize, Input)>,
    focus: usize,
    memory: Memory,
    pointer: Option<Point<ui::Pixels>>,
    pressed: Option<Point<ui::Pixels>>,
    /// The step the last input came from.
    pub step: usize,
}

impl Player {
    pub fn new(scenario: Scenario) -> Self {
        let mut queue = VecDeque::new();
        for (ix, step) in scenario.steps.into_iter().enumerate() {
            for input in expand(step) {
                queue.push_back((ix, input));
            }
        }
        Self {
            name: scenario.name,
            queue,
            focus: 0,
            memory: Memory::default(),
            pointer: None,
            pressed: None,
            step: 0,
        }
    }

    /// One frame before the first input, then one after each input.
    pub(super) fn frame_count(&self) -> usize {
        self.queue.len() + 1
    }

    /// The editor the keys go to.
    pub fn focus(&self) -> usize {
        self.focus
    }

    fn fail(&self, message: impl Into<String>) -> Failure {
        Failure { scenario: self.name, step: self.step, message: message.into() }
    }

    /// Plays the next input into the window.
    pub fn next(
        &mut self,
        editors: &[Entity<EditorView>],
        window: &mut Window,
        cx: &mut App,
    ) -> Result<Outcome, Failure> {
        let Some((step, input)) = self.queue.pop_front() else { return Ok(Outcome::Done) };
        self.step = step;
        let view = editors.get(self.focus).ok_or_else(|| self.fail("no such editor"))?.clone();
        match input {
            Input::Key(token) => {
                let keystroke = Keystroke::parse_with_os(&platform_keys(&token), os())
                    .map_err(|error| self.fail(format!("key {token}: {error:?}")))?;
                press(keystroke, window, cx);
            }
            Input::Char(ch) => {
                let text = ch.to_string();
                let key = if ch == ' ' { "space".to_owned() } else { text.to_lowercase() };
                let mut modifiers = Modifiers::none();
                modifiers.shift = ch.is_uppercase();
                press(Keystroke { modifiers, key, key_char: Some(text) }, window, cx);
            }
            Input::Mark(text) => view.update(cx, |view, cx| {
                let len = text.encode_utf16().count();
                view.replace_and_mark_text_in_range(None, &text, Some(len..len), window, cx);
            }),
            Input::Commit(text) => {
                view.update(cx, |view, cx| view.replace_text_in_range(None, &text, window, cx))
            }
            Input::Unmark => view.update(cx, |view, cx| {
                view.replace_and_mark_text_in_range(None, "", None, window, cx);
                view.unmark_text(window, cx);
            }),
            Input::Down(at, clicks, modifiers) => {
                let position = self.locate(&view, &at, cx)?;
                self.pressed = Some(position);
                let button = MouseButton::Left;
                let event = MouseDownEvent {
                    button,
                    position,
                    modifiers,
                    click_count: clicks,
                    first_mouse: false,
                };
                window.dispatch_event(PlatformInput::MouseDown(event), cx);
            }
            Input::Move(at, held) => {
                let position = self.locate(&view, &at, cx)?;
                let pressed_button = held.then_some(MouseButton::Left);
                let event = MouseMoveEvent { position, pressed_button, ..Default::default() };
                window.dispatch_event(PlatformInput::MouseMove(event), cx);
            }
            Input::Up(at, clicks, modifiers) => {
                let position = self.locate(&view, &at, cx)?;
                let button = MouseButton::Left;
                let event = MouseUpEvent { button, position, modifiers, click_count: clicks };
                window.dispatch_event(PlatformInput::MouseUp(event), cx);
            }
            Input::Wheel(down) => {
                let position = self.locate(&view, &Where::At(Target::Point(300., 300.)), cx)?;
                let delta = ScrollDelta::Pixels(point(px(0.), px(-down)));
                let event = ScrollEvent { position, delta, ..Default::default() };
                window.dispatch_event(PlatformInput::Scroll(event), cx);
            }
            Input::Clipboard(text) => cx.write_to_clipboard(ClipboardItem::new_string(text)),
            Input::Sync => sync(editors, cx).map_err(|error| self.fail(error))?,
            Input::Focus(ix) => {
                let editor = editors.get(ix).ok_or_else(|| self.fail("no such editor"))?;
                let handle = editor.read(cx).focus_handle(cx);
                window.focus(&handle, cx);
                self.focus = ix;
            }
            Input::Preset(preset) => view.update(cx, |view, cx| {
                view.state().update(cx, |state, cx| state.set_preset(preset, cx))
            }),
            Input::Pause(ms) => return Ok(Outcome::Pause(ms)),
            Input::Shot(name) => return Ok(Outcome::Shot(name)),
            Input::Host(call) => view.update(cx, |view, cx| view.state().update(cx, call)),
            Input::View(call) => view.update(cx, |view, cx| call(view, window, cx)),
            Input::Remember => {
                let doc = view.read(cx).state().read(cx).snapshot();
                let memory = &mut self.memory;
                memory.seen_before.extend(memory.ids.drain(..));
                memory.ids = doc.flat();
                memory.revs = memory.ids.iter().map(|id| (*id, doc.rev(*id))).collect();
            }
            Input::Expect(expected) => {
                check::check(&expected, editors, self.focus, &self.memory, cx)
                    .map_err(|error| self.fail(error))?;
            }
        }
        Ok(Outcome::Next)
    }

    fn locate(
        &mut self,
        view: &Entity<EditorView>,
        at: &Where,
        cx: &App,
    ) -> Result<Point<ui::Pixels>, Failure> {
        let view = view.read(cx);
        let found = match at {
            Where::Last => self.pointer,
            Where::At(target) => check::point_of(view, target, cx),
            Where::Toward(to, part) => match (self.pressed, check::point_of(view, to, cx)) {
                (Some(a), Some(b)) => {
                    Some(point(a.x + (b.x - a.x) * *part, a.y + (b.y - a.y) * *part))
                }
                _ => None,
            },
        };
        self.pointer = found.or(self.pointer);
        found.ok_or_else(|| self.fail("the target is not drawn"))
    }
}

/// A key press and its release, as a platform window sends them.
fn press(keystroke: Keystroke, window: &mut Window, cx: &mut App) {
    window.dispatch_keystroke(keystroke.clone(), cx);
    let up = KeyUpEvent { keystroke };
    window.dispatch_event(PlatformInput::KeyUp(up), cx);
}

fn expand(step: Step) -> Vec<Input> {
    let none = Modifiers::none();
    match step {
        Step::Type(text) => text.chars().map(Input::Char).collect(),
        Step::Keys(keys) => keys.split_whitespace().map(|k| Input::Key(k.to_owned())).collect(),
        Step::Compose(marked, commit) => {
            let mut out: Vec<_> = marked.into_iter().map(Input::Mark).collect();
            out.push(Input::Commit(commit));
            out
        }
        Step::Mark(marked) => vec![Input::Mark(marked)],
        Step::Commit(text) => vec![Input::Commit(text)],
        Step::ComposeCancel(marked) => vec![Input::Mark(marked), Input::Unmark],
        Step::Click { at, clicks, shift, secondary } => {
            let mut modifiers = none;
            modifiers.shift = shift;
            if secondary {
                if cfg!(target_os = "macos") {
                    modifiers.platform = true;
                } else {
                    modifiers.control = true;
                }
            }
            vec![
                Input::Move(Where::At(at), false),
                Input::Down(Where::Last, clicks, modifiers),
                Input::Up(Where::Last, clicks, modifiers),
            ]
        }
        Step::Drag { from, to } => drag(from, to, None),
        Step::DragHandle { block, to, escape } => drag(Target::Handle(block), to, Some(escape)),
        Step::Press(at) => {
            vec![Input::Move(Where::At(at), false), Input::Down(Where::Last, 1, none)]
        }
        Step::MoveHeld(at) => vec![Input::Move(Where::At(at), true)],
        Step::Release(at) => vec![Input::Up(Where::At(at), 1, none)],
        Step::Hover(at) => vec![Input::Move(Where::At(at), false)],
        Step::Wheel(down) => vec![Input::Wheel(down)],
        Step::Clipboard(text) => vec![Input::Clipboard(text)],
        Step::Sync => vec![Input::Sync],
        Step::Focus(ix) => vec![Input::Focus(ix)],
        Step::Preset(preset) => vec![Input::Preset(preset)],
        Step::Pause(ms) => vec![Input::Pause(ms)],
        Step::Shot(name) => vec![Input::Shot(name)],
        Step::Host(_, call) => vec![Input::Host(call)],
        Step::View(_, call) => vec![Input::View(call)],
        Step::Remember => vec![Input::Remember],
        Step::Expect(check) => vec![Input::Expect(check)],
    }
}

/// A press, three moves on the way and a release; or, for a handle
/// with `escape`, Escape before the release.
fn drag(from: Target, to: Target, escape: Option<bool>) -> Vec<Input> {
    let mut out =
        vec![Input::Move(Where::At(from), false), Input::Down(Where::Last, 1, Modifiers::none())];
    for part in [0.25, 0.5, 0.75] {
        out.push(Input::Move(Where::Toward(to.clone(), part), true));
    }
    out.push(Input::Move(Where::At(to.clone()), true));
    if escape == Some(true) {
        out.push(Input::Key("escape".to_owned()));
    }
    out.push(Input::Up(Where::Last, 1, Modifiers::none()));
    out
}

/// Exchanges what each of two editors has that the other lacks.
fn sync(editors: &[Entity<EditorView>], cx: &mut App) -> Result<(), String> {
    let [a, b] = editors else { return Err("sync needs two editors".to_owned()) };
    let states = [a.read(cx).state().clone(), b.read(cx).state().clone()];
    for (from, to) in [(0, 1), (1, 0)] {
        let version = states[to].update(cx, |s, _| s.store_mut().version());
        let bytes = states[from]
            .update(cx, |s, _| s.store_mut().export_since(&version))
            .map_err(|error| format!("export: {error:?}"))?;
        states[to].update(cx, |s, cx| {
            s.merge(&bytes, cx).map(|_| ()).map_err(|error| format!("import: {error:?}"))
        })?;
    }
    Ok(())
}

pub(crate) fn os() -> OperatingSystem {
    if cfg!(target_os = "macos") {
        OperatingSystem::Mac
    } else if cfg!(target_os = "windows") {
        OperatingSystem::Windows
    } else {
        OperatingSystem::Linux
    }
}

/// A key token with the platform's modifiers put in.
pub(crate) fn platform_keys(token: &str) -> String {
    let mac = cfg!(target_os = "macos");
    token
        .replace("line-backspace", if mac { "cmd-backspace" } else { "ctrl-shift-backspace" })
        .replace("line-delete", if mac { "cmd-delete" } else { "ctrl-shift-delete" })
        .replace("secondary", if mac { "cmd" } else { "ctrl" })
        .replace("word", if mac { "alt" } else { "ctrl" })
        .replace("document-start", if mac { "cmd-up" } else { "ctrl-home" })
        .replace("document-end", if mac { "cmd-down" } else { "ctrl-end" })
}
