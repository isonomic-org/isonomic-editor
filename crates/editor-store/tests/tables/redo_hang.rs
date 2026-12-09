// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! BUG-20: a redo that never returns, met by one seeded run of two
//! replicas editing two tables (`seeded.rs`). The run is the same every
//! time; the redo at step 139, on the second replica, does not return.

use std::sync::mpsc;
use std::thread;
use std::time::Duration;

#[test]
#[ignore = "BUG-20"]
fn a_redo_after_seeded_table_edits_returns() {
    let (done, wait) = mpsc::channel();
    thread::spawn(move || {
        crate::seeded::run(12972, 150, "xy");
        let _ = done.send(());
    });
    // Run only on request; a run that hangs fails here instead of
    // holding the test binary for ever.
    let finished = wait.recv_timeout(Duration::from_secs(120));
    assert!(finished.is_ok(), "BUG-20: the redo at step 139 did not return");
}
