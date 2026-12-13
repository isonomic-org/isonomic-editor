// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A test runner for the end-to-end suite that plays every case on the
//! process's main thread. macOS makes its platform only there, and the
//! standard runner plays each test on a thread of its own. Its output
//! and arguments follow the standard runner's, as far as the suite and
//! `qa/e2e/run.sh` use them: name filters, `--exact`, `--skip`,
//! `--ignored`, `--include-ignored` and `--list`.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Instant;

/// One case: its name, the logged bug it shows if it is ignored, and
/// what it plays.
pub struct Case {
    pub name: &'static str,
    pub ignore: Option<&'static str>,
    pub run: fn(),
}

#[derive(Default)]
struct Args {
    filters: Vec<String>,
    skips: Vec<String>,
    exact: bool,
    ignored: bool,
    include_ignored: bool,
    list: bool,
}

fn args() -> Args {
    let mut args = Args::default();
    let mut given = std::env::args().skip(1);
    while let Some(arg) = given.next() {
        match arg.as_str() {
            "--exact" => args.exact = true,
            "--ignored" => args.ignored = true,
            "--include-ignored" => args.include_ignored = true,
            "--list" => args.list = true,
            "--skip" => args.skips.extend(given.next()),
            // Options of the standard runner that take a value and do
            // not apply here.
            "--test-threads" | "--format" | "--color" | "--logfile" | "-Z" => {
                given.next();
            }
            other if other.starts_with('-') => {}
            filter => args.filters.push(filter.to_owned()),
        }
    }
    args
}

impl Args {
    fn selects(&self, name: &str) -> bool {
        let hit = |filter: &String| {
            if self.exact { name == filter } else { name.contains(filter.as_str()) }
        };
        (self.filters.is_empty() || self.filters.iter().any(hit))
            && !self.skips.iter().any(|skip| name.contains(skip.as_str()))
    }
}

/// Plays the selected cases in order and exits as the standard runner
/// does: 0 when none failed, 101 otherwise.
pub fn main(cases: &[Case]) {
    let args = args();
    // With `--ignored`, the cases that are not ignored are filtered out.
    let selected: Vec<&Case> = cases
        .iter()
        .filter(|case| args.selects(case.name) && !(args.ignored && case.ignore.is_none()))
        .collect();
    let filtered = cases.len() - selected.len();
    if args.list {
        for case in &selected {
            println!("{}: test", case.name);
        }
        return;
    }
    let started = Instant::now();
    println!("\nrunning {} tests", selected.len());
    let (mut passed, mut failed, mut ignored) = (0, 0, 0);
    let mut failures = Vec::new();
    for case in selected {
        let skip = case.ignore.is_some() && !(args.ignored || args.include_ignored);
        if skip {
            match case.ignore {
                Some(why) => println!("test {} ... ignored, {why}", case.name),
                None => println!("test {} ... ignored", case.name),
            }
            ignored += 1;
            continue;
        }
        match catch_unwind(AssertUnwindSafe(case.run)) {
            Ok(()) => {
                println!("test {} ... ok", case.name);
                passed += 1;
            }
            Err(_) => {
                println!("test {} ... FAILED", case.name);
                failures.push(case.name);
                failed += 1;
            }
        }
    }
    if !failures.is_empty() {
        println!("\nfailures:");
        for name in &failures {
            println!("    {name}");
        }
    }
    let verdict = if failed == 0 { "ok" } else { "FAILED" };
    println!(
        "\ntest result: {verdict}. {passed} passed; {failed} failed; {ignored} ignored; \
         0 measured; {filtered} filtered out; finished in {:.2}s\n",
        started.elapsed().as_secs_f64()
    );
    if failed > 0 {
        std::process::exit(101);
    }
}
