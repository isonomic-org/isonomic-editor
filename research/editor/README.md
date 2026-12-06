# Editor research sweep, batch 1

Research for the block editor engine: the document model, the replicated store, commands, formats and the editor view. Written on 2026-12-06 against `main` at 73fd0e3. No engine code changed.

This directory is to be mirrored to the research repository under `editor/`. It lives here because this checkout is the only place the job could write.

## What is here

| File | What it holds |
|---|---|
| [features.md](features.md) | The index of every feature and interaction, by area, with counts by status. One row per feature in `features/<area>.md` |
| [references.md](references.md) | The index of source files in the best editors, by area. Feature for feature in `references/<area>.md` |
| `strategy/<area>.md` | Our design for each area: what it is, where we stand, numbered decisions with reasons, order of work, open questions |
| `qa/<area>.md` | The test plan for each area: cases, edge cases, input methods, collaboration conflicts, performance budgets, what is automated today |
| [videos.md](videos.md) | Per area, the public demos to record as references and the clips of our build to record beside them |
| [findings.md](findings.md) | Where code, specification and feature list disagree, found while writing this |

There are 22 areas. Each has the same slug in all four directories, for example `features/lists.md`, `references/lists.md`, `strategy/lists.md`, `qa/lists.md`.

## How to read it

- A feature has an ID: a prefix for its area and a number, for example `LST-04`. A test case has `QA-` before the same prefix, for example `QA-LST-12`.
- Status is one word, as in `docs/FEATURES.md`: **done** (built and tested), **partial** (built in part, or built and not yet checked by hand on macOS), **missing**.
- A test case has a level: **headless** (a test in `crates/editor-blocks/tests` or beside the crate), **view** (a headless window test in `crates/editor-gpui/tests`), **hand** (on the test machines).
- "To decide" in a test plan marks behavior the specification does not state. Those are collected at the end of each plan and are the questions to answer before the test is written.

## How it was made

- Status comes from `docs/FEATURES.md`, `docs/status.md`, `docs/keys.md` and from reading the code and tests under `crates/`. `docs/FEATURES.md` has 101 rows at the grain of the specification; this sweep splits them into single interactions and adds what the best editors have that the specification does not name.
- The task named `docs/architecture.md` for context. There is no such file; `docs/spec.md` and its five parts under `docs/spec/` were used.
- Every source link in `references/` was checked against the file tree of the project's default branch on 2026-12-06. Links are to branches, not commits, so a file may move later; the project and path say what to look for.
- Every demo link in `videos.md` answered on the same day, except one site that refuses automated requests and is marked.

## Names

The repository's rule is that no other product is named outside dependency manifests and the third-party notices. A reference list cannot follow it. The exception is kept as small as it can be: other projects are named only in `references.md`, `references/` and `videos.md`. The feature lists, strategies and test plans say "the reference editors", "the replication library", "the component library" and "the UI framework", and link to the references. If the exception is not wanted in this repository, those three paths are the ones to keep only in the research repository.
