// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The example opens its two windows headless and does what its
//! buttons say.

use std::time::Duration;

use isonomic_editor::live::LinkState;
// The test attribute expands to paths under this name.
use isonomic_editor::ui as gpui;
use isonomic_editor::ui::{self, Entity, TestAppContext, VisualTestContext};
use live::{ANSWER, PACE, Pane, Room, SAMPLE};

fn draw(cx: &mut VisualTestContext) {
    for _ in 0..5 {
        cx.executor().advance_clock(Duration::from_millis(20));
        cx.run_until_parked();
    }
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn md(pane: &Entity<Pane>, cx: &mut VisualTestContext) -> String {
    cx.read(|cx| pane.read(cx).editor().markdown(cx))
}

#[ui::test]
fn two_windows_and_an_agent_share_a_page(cx: &mut TestAppContext) {
    cx.update(isonomic_editor::init);
    let room = cx.update(Room::new).unwrap();
    let (first, one) = cx.add_window_view(|_, cx| Pane::new(&room, false, cx));
    let mut one = one.clone();
    let (second, two) = one.add_window_view(|_, cx| Pane::new(&room, true, cx));
    let mut two = two.clone();
    draw(&mut one);
    assert_eq!(one.read(|cx| first.read(cx).state(cx)), LinkState::Live);

    one.update(|window, cx| first.read(cx).editor().clone().focus(window, cx));
    one.simulate_input("Our ");
    draw(&mut one);
    draw(&mut two);
    assert_eq!(md(&second, &mut two), SAMPLE.replace("# ", "# Our "));
    let peers = two.read(|cx| second.read(cx).editor().peers(cx));
    assert_eq!(peers.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Ada", "Agent"]);

    // Asked in one window, then in the other: it starts again there.
    first.update(&mut one, |pane, cx| pane.ask(cx));
    draw(&mut one);
    // The agent writes while the first window is offline.
    second.update(&mut two, |pane, cx| pane.ask(cx));
    first.update(&mut one, |pane, cx| pane.toggle_link(cx));
    one.simulate_input("own ");
    for _ in ANSWER.split(' ') {
        two.executor().advance_clock(PACE);
        two.run_until_parked();
    }
    draw(&mut two);
    assert!(md(&second, &mut two).trim_end().ends_with(ANSWER));
    assert!(!md(&first, &mut one).contains(ANSWER));
    assert!(!md(&second, &mut two).contains("own"));

    first.update(&mut one, |pane, cx| pane.toggle_link(cx));
    draw(&mut one);
    draw(&mut two);
    assert_eq!(md(&first, &mut one), md(&second, &mut two));
    assert!(md(&first, &mut one).starts_with("# Our own Shared page"));
}
