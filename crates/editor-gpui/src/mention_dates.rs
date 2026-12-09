// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The dates the mention menu offers itself, with or without a host
//! (B29): today, tomorrow and yesterday by name, and a date typed after
//! the `@` as `2026-12-09`, `2026-12-09T14:30` or `2026-12-09 14:30`.
//! Today is the editor's calendar's; nothing is fetched.

use editor_model::{DATE_KIND, Date};

use crate::host::MentionHit;

/// The days offered by name, and how far each is from today.
pub const NAMED_DAYS: [(&str, i64); 3] = [("Today", 0), ("Tomorrow", 1), ("Yesterday", -1)];

/// The dates the menu offers for `query`: the named days whose name
/// starts with it, ignoring case, then the date it spells, each once.
pub fn date_hits(query: &str, today: Date) -> Vec<MentionHit> {
    let lower = query.trim().to_lowercase();
    let named = NAMED_DAYS.iter().filter(|(name, _)| name.to_lowercase().starts_with(&lower));
    let mut out: Vec<MentionHit> = named
        .filter_map(|(name, offset)| Some(hit(today.add_days(*offset)?).detail(*name)))
        .collect();
    let typed = query.trim();
    let spelled = Date::parse(typed).or_else(|| Date::parse(&typed.replacen(' ', "T", 1)));
    if let Some(date) = spelled.filter(|date| !out.iter().any(|hit| hit.id == date.iso())) {
        out.push(hit(date));
    }
    out
}

fn hit(date: Date) -> MentionHit {
    MentionHit::new(DATE_KIND, date.iso(), date.readable())
}
