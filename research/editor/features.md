# Features

Every editor feature and interaction, one row each, with its status in our code. The rows are in `features/<area>.md`; this page is the index and the count.

**done**: built and tested. **partial**: built in part, or built and not yet checked where the specification asks (by hand, on macOS). **missing**: not built. These are the words `docs/FEATURES.md` uses; that list has 101 rows at the grain of the specification, and this one splits them into single interactions and adds what the best editors have that the specification does not name. A row here that is `missing` is therefore not always a promise in the specification.

Count on 2026-12-06: 764 rows. 343 done, 167 partial, 254 missing.

| Area | IDs | Rows | Done | Partial | Missing | Strategy | Test plan | References |
|---|---|---|---|---|---|---|---|---|
| [Document model](features/document-model.md) | `MOD` | 27 | 20 | 5 | 2 | [strategy](strategy/document-model.md) | [76 cases](qa/document-model.md) | [sources](references/document-model.md) |
| [Store and transactions](features/store-and-transactions.md) | `STO` | 29 | 22 | 2 | 5 | [strategy](strategy/store-and-transactions.md) | [58 cases](qa/store-and-transactions.md) | [sources](references/store-and-transactions.md) |
| [Undo and redo](features/undo-redo.md) | `UND` | 26 | 16 | 5 | 5 | [strategy](strategy/undo-redo.md) | [71 cases](qa/undo-redo.md) | [sources](references/undo-redo.md) |
| [Collaboration and sync](features/collaboration.md) | `COL` | 30 | 11 | 8 | 11 | [strategy](strategy/collaboration.md) | [83 cases](qa/collaboration.md) | [sources](references/collaboration.md) |
| [Limits, normalization and robustness](features/limits-and-robustness.md) | `LIM` | 33 | 19 | 7 | 7 | [strategy](strategy/limits-and-robustness.md) | [76 cases](qa/limits-and-robustness.md) | [sources](references/limits-and-robustness.md) |
| [Text editing](features/text-editing.md) | `TXT` | 28 | 20 | 3 | 5 | [strategy](strategy/text-editing.md) | [87 cases](qa/text-editing.md) | [sources](references/text-editing.md) |
| [Positions and selection](features/selection.md) | `SEL` | 32 | 19 | 6 | 7 | [strategy](strategy/selection.md) | [77 cases](qa/selection.md) | [sources](references/selection.md) |
| [Keyboard and input rules](features/keyboard-and-input-rules.md) | `KEY` | 40 | 23 | 7 | 10 | [strategy](strategy/keyboard-and-input-rules.md) | [93 cases](qa/keyboard-and-input-rules.md) | [sources](references/keyboard-and-input-rules.md) |
| [IME and text input](features/ime.md) | `IME` | 26 | 6 | 16 | 4 | [strategy](strategy/ime.md) | [86 cases](qa/ime.md) | [sources](references/ime.md) |
| [Pointer and drag and drop](features/pointer-and-drag.md) | `PTR` | 40 | 18 | 11 | 11 | [strategy](strategy/pointer-and-drag.md) | [96 cases](qa/pointer-and-drag.md) | [sources](references/pointer-and-drag.md) |
| [Accessibility and languages](features/accessibility-and-languages.md) | `A11` | 30 | 3 | 10 | 17 | [strategy](strategy/accessibility-and-languages.md) | [93 cases](qa/accessibility-and-languages.md) | [sources](references/accessibility-and-languages.md) |
| [Marks and links](features/marks-and-links.md) | `MRK` | 40 | 20 | 9 | 11 | [strategy](strategy/marks-and-links.md) | [88 cases](qa/marks-and-links.md) | [sources](references/marks-and-links.md) |
| [Standard blocks](features/blocks.md) | `BLK` | 45 | 22 | 13 | 10 | [strategy](strategy/blocks.md) | [99 cases](qa/blocks.md) | [sources](references/blocks.md) |
| [Lists](features/lists.md) | `LST` | 36 | 24 | 4 | 8 | [strategy](strategy/lists.md) | [98 cases](qa/lists.md) | [sources](references/lists.md) |
| [Tables](features/tables.md) | `TBL` | 36 | 0 | 2 | 34 | [strategy](strategy/tables.md) | [98 cases](qa/tables.md) | [sources](references/tables.md) |
| [Embeds and inline atoms](features/embeds-and-atoms.md) | `EMB` | 36 | 6 | 2 | 28 | [strategy](strategy/embeds-and-atoms.md) | [97 cases](qa/embeds-and-atoms.md) | [sources](references/embeds-and-atoms.md) |
| [Extension API, agents and document services](features/extensions-and-agents.md) | `EXT` | 38 | 7 | 6 | 25 | [strategy](strategy/extensions-and-agents.md) | [100 cases](qa/extensions-and-agents.md) | [sources](references/extensions-and-agents.md) |
| [Clipboard and paste](features/clipboard-and-paste.md) | `CLP` | 32 | 12 | 10 | 10 | [strategy](strategy/clipboard-and-paste.md) | [82 cases](qa/clipboard-and-paste.md) | [sources](references/clipboard-and-paste.md) |
| [Formats](features/formats.md) | `FMT` | 34 | 20 | 5 | 9 | [strategy](strategy/formats.md) | [82 cases](qa/formats.md) | [sources](references/formats.md) |
| [Chrome and presets](features/chrome.md) | `CHR` | 45 | 17 | 15 | 13 | [strategy](strategy/chrome.md) | [113 cases](qa/chrome.md) | [sources](references/chrome.md) |
| [Find and replace](features/find-and-replace.md) | `FND` | 39 | 18 | 9 | 12 | [strategy](strategy/find-and-replace.md) | [89 cases](qa/find-and-replace.md) | [sources](references/find-and-replace.md) |
| [Rendering and performance](features/rendering-and-performance.md) | `RND` | 42 | 20 | 12 | 10 | [strategy](strategy/rendering-and-performance.md) | [84 cases](qa/rendering-and-performance.md) | [sources](references/rendering-and-performance.md) |
| **All** | | **764** | **343** | **167** | **254** | | **1926 cases** | |

## Reading the numbers

- The model, the store, text editing, selection and the keyboard are mostly done. They are the headless half of M1 and the part with the most tests.
- Input methods are mostly partial, and so is about a third of the pointer, chrome and block rows: built and tested in headless windows, and not yet used by hand on macOS. One pass of the by-hand plans in `qa/` on the Intel Mac would move more rows than any code.
- Tables, embeds, the extension interface, agents, collaboration beyond the store, and accessibility are mostly missing. They are M3 to M6 and several wait on other repositories (R4 to R6, S1, V1, `Host`).
- What disagrees between code, specification and feature list is in [findings.md](findings.md).

## Each row

| Column | Meaning |
|---|---|
| ID | Area prefix and number. Stable: a row is never renumbered; new rows take the next number |
| Feature or interaction | One thing a person does or the engine guarantees |
| Status | `done`, `partial` or `missing` |
| In our code | The file, function or test that is the evidence, or what a missing row waits on |
