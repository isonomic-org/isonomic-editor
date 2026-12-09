// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Dates in text: reading, writing, moving by days, and damaged atoms.

use editor_model::{Atom, Date, PropValue, Props, date_atom, date_of};

#[test]
fn dates_read_and_write_exactly() {
    let day = Date::day(2026, 12, 9).unwrap();
    assert_eq!(day.iso(), "2026-12-09");
    assert_eq!(day.readable(), "9 Dec 2026");
    let timed = day.at(14, 5).unwrap();
    assert_eq!(timed.iso(), "2026-12-09T14:05");
    assert_eq!(timed.readable(), "9 Dec 2026, 14:05");
    assert_eq!(Date::parse("2026-12-09"), Some(day));
    assert_eq!(Date::parse("2026-12-09T14:05"), Some(timed));
    assert_eq!(Date::parse_prefix("2026-12-09T14:05 then"), Some((timed, 16)));
    assert_eq!(Date::parse_prefix("2026-12-09T1"), Some((day, 10)), "a part time is not taken");
    assert_eq!(Date::parse("2024-02-29").map(|d| d.day_of_month()), Some(29));
    for bad in [
        "",
        "2026",
        "2026-13-01",
        "2026-00-10",
        "2026-02-29",
        "2026-04-31",
        "0000-01-01",
        "2026-1-01",
        "2026-12-09T24:00",
        "2026-12-09T10:60",
        "2026-12-09T10:00Z",
        "2026-12-09T10:00:00",
        "２０２６-12-09",
        "2026-12-09 ",
        "-2026-12-09",
    ] {
        assert_eq!(Date::parse(bad), None, "{bad:?}");
    }
}

#[test]
fn days_count_from_1970_both_ways() {
    let epoch = Date::from_days(0).unwrap();
    assert_eq!(epoch.iso(), "1970-01-01");
    assert_eq!(Date::from_days(20_431).unwrap().iso(), "2025-12-09");
    assert_eq!(Date::from_days(-1).unwrap().iso(), "1969-12-31");
    for days in (-719_162..2_932_896).step_by(997) {
        let date = Date::from_days(days).unwrap();
        assert_eq!(date.days(), days);
        assert_eq!(Date::parse(&date.iso()), Some(date));
    }
    assert_eq!(Date::from_days(-719_163), None, "before the year 1");
    assert_eq!(Date::from_days(i64::MAX), None);
    let last = Date::day(9999, 12, 31).unwrap();
    assert_eq!(last.add_days(1), None);
    let new_year = Date::day(2026, 12, 31).unwrap().add_days(1).unwrap();
    assert_eq!(new_year.iso(), "2027-01-01");
}

#[test]
fn a_date_atom_holds_its_date_and_a_damaged_one_none() {
    let day = Date::day(2026, 12, 9).unwrap();
    let atom = date_atom(day);
    assert_eq!(date_of(&atom), Some(day));
    let label = atom.attrs.get("label").and_then(PropValue::as_text);
    assert_eq!(label, Some("9 Dec 2026"));
    let with = |pairs: &[(&str, PropValue)]| {
        let attrs: Props = pairs.iter().map(|(k, v)| ((*k).to_owned(), v.clone())).collect();
        Atom { kind: "mention".to_owned(), attrs }
    };
    let text = |s: &str| PropValue::Text(s.to_owned());
    for damaged in [
        with(&[]),
        with(&[("kind", text("date"))]),
        with(&[("kind", text("date")), ("id", text("tomorrow"))]),
        with(&[("kind", text("date")), ("id", PropValue::Int(20_000))]),
        with(&[("kind", text("user")), ("id", text("2026-12-09"))]),
        with(&[("kind", PropValue::Bool(true)), ("id", text("2026-12-09"))]),
        Atom { kind: "equation".to_owned(), attrs: atom.attrs.clone() },
    ] {
        assert_eq!(date_of(&damaged), None, "{damaged:?}");
    }
}
