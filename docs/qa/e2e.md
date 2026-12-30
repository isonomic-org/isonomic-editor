# End-to-end UI tests

The suite drives the editor's view the way a person does and checks what results. It lives behind the `e2e` feature of `editor-gpui`, so it changes nothing the editor does and builds only when asked for (and in the shared checks, which build every feature).

## What it is

- **A scenario** (`crates/editor-gpui/src/e2e/script.rs`) is a Markdown document, one editor or two replicas side by side, and a list of steps: typing, key presses, input-method composition (marked text, commit, cancel), clicks with a count and modifiers, drags, block handles, hover, the wheel, the clipboard, a change of preset, exchanging changes between the replicas, and checks. A check reads the document (Markdown, a block's text or type, the block count, IDs, revisions), the selection, the chrome (insert menu, block menu, toolbar, search) or the clipboard.
- **Targets** are found from the last frame's geometry when the step runs: a caret position, the end of a block, a block's handle, a point left of its text (a to-do's box, a toggle's triangle), a row of the block menu, a toolbar button, a table of contents entry, the code language button and list, the replace buttons.
- **Every input is a window event.** Keys go through the key bindings and then the input handler, as a platform window sends them; the pointer goes through hit testing. An input method's marked text and commit go through the view's input handler.
- **The catalogue** (`crates/editor-gpui/src/e2e/catalogue/`) has 123 scenarios, by the sections of `docs/FEATURES.md`. Every feature is either played by at least one scenario or listed in `UNCOVERED` with the reason (not built, or nothing to do in the window); a test fails if one is neither, or both.

## Running it

| Command | Does |
|---|---|
| `cargo test -p editor-gpui --features e2e --test e2e` | Every scenario in a headless window with the real text system. |
| `EDITOR_E2E_SHOTS=<dir> cargo test …` | The same, with a screenshot at the end of each scenario, at each `shot` step and where one fails. Needs the real renderer: Metal on macOS, Vulkan on Linux (a software driver is enough). On Windows recorded tests use offscreen Vulkan and a system font. |
| `cargo test … -- --ignored` | Only the scenarios that show a logged bug ([`ui-bugs.md`](ui-bugs.md)). |
| `cargo run -p editor-gpui --features e2e --example e2e_window -- <scenario> [ms]` | One scenario in an ordinary window, an input every `ms` milliseconds (default 120), for watching or recording. `--list` names them. `EDITOR_E2E_KEEP_GOING=1` plays on past a failed check. |
| `qa/e2e/run.sh [out]` | One machine's run (below). |

The suite has its own runner (`tests/e2e_harness/`), which plays every scenario one after another on the main thread: macOS makes its platform only there, and the standard runner plays each test on a thread of its own. It takes the standard runner's name filters, `--exact`, `--skip`, `--ignored`, `--include-ignored` and `--list`, and prints the same lines and totals.

On Linux without a display, an ordinary window needs a virtual display; the window's renderer may need to be told to use Vulkan when the display has no direct rendering.

## One machine's run

`qa/e2e/run.sh` runs the same steps on Linux, macOS and Windows (under bash) and writes `runs/editor/<os>-<arch>/` (ignored by git):

| File | Holds |
|---|---|
| `status.md` | One table of steps and results, and one of the logged bugs: still showing, or passing now. |
| `suite.log` | The suite. |
| `bugs.log` | The ignored scenarios played. |
| `window.log` | With `EDITOR_E2E_WINDOW=1`: every scenario again in an ordinary window, or those named in `EDITOR_E2E_ONLY`, each stopped and failed after `EDITOR_E2E_LIMIT` seconds (default 120). Started by hand, the workflow's `only` input sets the names. |
| `shots/` | The screenshots, `<scenario>-<name>.png`, for a local run without video. |
| `capture-*/` | A fresh directory for each recorded run with the suite log, numbered PNGs and named screenshots in `shots/`, expected counts in `recordings.txt` and one MP4 per scenario in `videos/`. |
| `recording.log` | Decoded frame counts or the recording error. |

The run fails when a scenario fails that is not a logged bug. CI also requires video for every executed headless scenario. The catalogue consistency check has no window. The player captures the initial state and each input result. The recording step matches the runner’s results to the planned counts and decodes each video to verify its frame count. Playback is four frames per second, independent of input timing.

For local video, set `EDITOR_E2E_RECORD=true` when running `qa/e2e/run.sh` with FFmpeg and a working renderer. The hosted Windows job uses pinned tools in a temporary directory and registers the software Vulkan driver only on the disposable GitHub-hosted Windows runner. Local and self-hosted Windows machines need their own Vulkan driver and FFmpeg.

`.github/workflows/editor-e2e.yml` runs it every night and by hand on GitHub's Linux and Windows machines, through the organization's shared UI QA workflow (checks `ui-qa / linux` and `ui-qa / windows`); each machine's folder is a run artifact for seven days. Started by hand with the `macos` input (`gh workflow run editor-e2e.yml -f macos=true`), it runs on GitHub's macOS machines too; the nightly run never does. On Linux the shared checks already run the headless suite on every pull request.

## Adding a scenario

Add it to the catalogue file of its section, with the feature numbers it covers, and add its name to the list in `crates/editor-gpui/tests/e2e.rs`. A scenario that shows a bug gets an entry in [`ui-bugs.md`](ui-bugs.md) and `#[ignore = "UI-NN"]` in that list.
