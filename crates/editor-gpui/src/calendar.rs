// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where an editor reads today's date, for the dates the mention menu
//! offers (B29). Like the clock views are timed by, it is given, so a
//! test fixes the day.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use editor_model::Date;

/// Today's date for an editor.
pub trait Calendar: 'static {
    /// The day it is where the person is.
    fn today(&self) -> Date;
}

/// The machine's clock, read as a date in UTC. An app that knows the
/// person's time zone gives a calendar of its own.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemCalendar;

impl Calendar for SystemCalendar {
    fn today(&self) -> Date {
        let seconds = match SystemTime::now().duration_since(UNIX_EPOCH) {
            Ok(since) => i64::try_from(since.as_secs()).unwrap_or(i64::MAX),
            Err(before) => -i64::try_from(before.duration().as_secs()).unwrap_or(i64::MAX),
        };
        Date::from_days(seconds.div_euclid(86_400)).unwrap_or_default()
    }
}

/// A calendar whose day moves only when it is told to, for tests:
/// clones share one day.
#[derive(Clone, Debug)]
pub struct FixedCalendar {
    today: Rc<Cell<Date>>,
}

impl FixedCalendar {
    pub fn new(today: Date) -> Self {
        Self { today: Rc::new(Cell::new(today)) }
    }

    pub fn set(&self, today: Date) {
        self.today.set(today);
    }
}

impl Calendar for FixedCalendar {
    fn today(&self) -> Date {
        self.today.get()
    }
}
