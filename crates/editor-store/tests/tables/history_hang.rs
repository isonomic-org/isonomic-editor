// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! BUG-20: an undo or a redo that never returns, met by seeded runs of
//! two replicas editing two tables (`seeded.rs`). Each run is the same
//! every time: the redo at step 139 of seed 12972, and the undo at step
//! 126 of seed 2949, both on the second replica, do not return.

use std::sync::mpsc;
use std::thread;
use std::time::Duration;

/// Replays a seeded run in a thread; whether it finished. Run only on
/// request: a replay that hangs fails here instead of holding the test
/// binary for ever. The guard only reports a hang; the spinning thread
/// stops when the test process exits. A replay that panics fails with
/// its own message, not as a hang.
fn finishes(seed: u64) -> bool {
    let (done, wait) = mpsc::channel();
    let replay = thread::spawn(move || {
        crate::seeded::run(seed, 150, "xy");
        let _ = done.send(());
    });
    match wait.recv_timeout(Duration::from_secs(120)) {
        Ok(()) => true,
        Err(mpsc::RecvTimeoutError::Timeout) => false,
        Err(mpsc::RecvTimeoutError::Disconnected) => match replay.join() {
            Ok(()) => true,
            Err(panic) => std::panic::resume_unwind(panic),
        },
    }
}

#[test]
#[ignore = "BUG-20"]
fn a_redo_after_seeded_table_edits_returns() {
    assert!(finishes(12972), "BUG-20: the redo at step 139 of seed 12972 did not return");
}

#[test]
#[ignore = "BUG-20"]
fn an_undo_after_seeded_table_edits_returns() {
    assert!(finishes(2949), "BUG-20: the undo at step 126 of seed 2949 did not return");
}
