// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Dates in text (B29): a mention of kind `date` whose ID is an ISO
//! date, `2026-12-09`, or a date and a time of day, `2026-12-09T14:30`,
//! with no time zone. It is drawn and written in a readable form, read
//! back from Markdown, and kept exactly in canonical JSON.

use std::fmt;

use crate::{Atom, PropValue};

/// The atom kind a date is carried in, the mention's.
const MENTION: &str = "mention";

/// The mention kind of a date.
pub const DATE_KIND: &str = "date";

const MONTHS: [&str; 12] =
    ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// A day of the calendar, from the year 1 to 9999, with a time of day
/// to the minute or none. Always valid: made only through [`Date::day`],
/// [`Date::parse`] and the methods that move it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    year: u16,
    month: u8,
    day: u8,
    time: Option<(u8, u8)>,
}

impl Default for Date {
    /// 1970-01-01, the day days are counted from.
    fn default() -> Self {
        Self { year: 1970, month: 1, day: 1, time: None }
    }
}

fn leap(year: u16) -> bool {
    year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400))
}

fn days_in(year: u16, month: u8) -> u8 {
    match month {
        2 if leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

impl Date {
    /// The day `year-month-day`, when there is one.
    pub fn day(year: u16, month: u8, day: u8) -> Option<Self> {
        let valid = (1..=9999).contains(&year)
            && (1..=12).contains(&month)
            && (1..=days_in(year, month)).contains(&day);
        valid.then_some(Self { year, month, day, time: None })
    }

    /// The same day at `hour:minute`, when that is a time of day.
    pub fn at(self, hour: u8, minute: u8) -> Option<Self> {
        (hour < 24 && minute < 60).then_some(Self { time: Some((hour, minute)), ..self })
    }

    pub fn year(&self) -> u16 {
        self.year
    }

    pub fn month(&self) -> u8 {
        self.month
    }

    pub fn day_of_month(&self) -> u8 {
        self.day
    }

    /// The time of day, as hour and minute, when it has one.
    pub fn time(&self) -> Option<(u8, u8)> {
        self.time
    }

    /// The day `days` after 1970-01-01 (before it, when negative).
    pub fn from_days(days: i64) -> Option<Self> {
        // Days to a civil date, counting in 400-year eras from March.
        let z = days.checked_add(719_468)?;
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = doy - (153 * mp + 2) / 5 + 1;
        let month = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = yoe + era * 400 + i64::from(month <= 2);
        Self::day(u16::try_from(year).ok()?, month as u8, day as u8)
    }

    /// How many days the day is after 1970-01-01.
    pub fn days(&self) -> i64 {
        let (month, year) = (i64::from(self.month), i64::from(self.year));
        let year = if month <= 2 { year - 1 } else { year };
        let era = year.div_euclid(400);
        let yoe = year.rem_euclid(400);
        let mp = if month > 2 { month - 3 } else { month + 9 };
        let doy = (153 * mp + 2) / 5 + i64::from(self.day) - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    /// The day `days` later (earlier, when negative), with no time.
    pub fn add_days(&self, days: i64) -> Option<Self> {
        Self::from_days(self.days().checked_add(days)?)
    }

    /// Reads `2026-12-09` or `2026-12-09T14:30` exactly; anything else,
    /// a time zone or seconds included, is `None`.
    pub fn parse(text: &str) -> Option<Self> {
        let (date, len) = Self::parse_prefix(text)?;
        (len == text.len()).then_some(date)
    }

    /// The date at the start of `text`, and how many bytes it takes:
    /// the time is taken when it follows in full.
    pub fn parse_prefix(text: &str) -> Option<(Self, usize)> {
        let bytes = text.as_bytes();
        let number = |at: usize, len: usize| -> Option<u16> {
            let digits = bytes.get(at..at + len)?;
            digits
                .iter()
                .all(u8::is_ascii_digit)
                .then(|| digits.iter().fold(0u16, |n, d| n * 10 + u16::from(d - b'0')))
        };
        let dash = |at: usize| bytes.get(at) == Some(&b'-');
        if !dash(4) || !dash(7) {
            return None;
        }
        let day = Self::day(number(0, 4)?, number(5, 2)? as u8, number(8, 2)? as u8)?;
        let timed = bytes.get(10) == Some(&b'T') && bytes.get(13) == Some(&b':');
        let time = timed.then(|| Some((number(11, 2)?, number(14, 2)?))).flatten();
        match time {
            Some((hour, minute)) => Some((day.at(hour as u8, minute as u8)?, 16)),
            None => Some((day, 10)),
        }
    }

    /// `2026-12-09`, or `2026-12-09T14:30` with a time.
    pub fn iso(&self) -> String {
        self.to_string()
    }

    /// `9 Dec 2026`, or `9 Dec 2026, 14:30` with a time.
    pub fn readable(&self) -> String {
        let month = MONTHS[usize::from(self.month - 1)];
        let day = format!("{} {month} {}", self.day, self.year);
        match self.time {
            Some((hour, minute)) => format!("{day}, {hour:02}:{minute:02}"),
            None => day,
        }
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)?;
        if let Some((hour, minute)) = self.time {
            write!(f, "T{hour:02}:{minute:02}")?;
        }
        Ok(())
    }
}

/// The date an atom holds: a mention of kind `date` whose ID reads as
/// a date. Any other atom, or a damaged one, is `None`.
pub fn date_of(atom: &Atom) -> Option<Date> {
    let text = |key: &str| atom.attrs.get(key).and_then(PropValue::as_text);
    let is_date = atom.kind == MENTION && text("kind") == Some(DATE_KIND);
    is_date.then(|| Date::parse(text("id")?)).flatten()
}

/// The atom for `date`: a mention of kind `date`, its ID the ISO form
/// and its label the readable one, which an editor that does not know
/// dates shows.
pub fn date_atom(date: Date) -> Atom {
    let text = |value: String| PropValue::Text(value);
    let attrs = crate::Props::from([
        ("kind".to_owned(), text(DATE_KIND.to_owned())),
        ("id".to_owned(), text(date.iso())),
        ("label".to_owned(), text(date.readable())),
    ]);
    Atom { kind: MENTION.to_owned(), attrs }
}
