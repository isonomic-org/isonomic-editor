# Progress

| Milestone | State |
|---|---|
| M0 Foundations | Workspace, rules, checks and CI are in. The tests pass and frames render on macOS. On the Intel Mac typing at 10,000 blocks is inside its budget (2.9 ms a frame) and opening was not (0.77 s against 150 ms, measured as a Markdown import on the main thread). Opening saved bytes now reads in the background and takes one frame of the drawing thread; it is about 250 ms to the first frame on the Mac (185 ms on the Linux machine), still over 150 ms. Showing the saved top of the document first brings the first frame to about 8 ms on the Mac (5 ms on the Linux machine), inside the budget, with the whole document swapped in when it is read. The view builds and passes its tests on the optional faster backend as well as the default one. The component library is pinned at its main of late 29 November (60d3866, with the cursor helpers). S1 is filed, V1 is met in Isonomic Views, and of the requests to the component library R1, R2, R3 and R7 are met; R4 to R6 are worked on there. |
| M1 Core editing | Headless half done: tier 1 blocks, marks, cross-block selection, undo, input rules, JSON and Markdown, limits. View half started: drawing, selection, keyboard (with End at a wrapped line's end), pointer with its cursors, text input, clipboard, scrolling and drawing only the rows in view work in headless windows and render on Linux and macOS; not yet used by hand. |
| M2 Block UX | Started: only the rows in view are drawn, the insert menu works, find steps through matches, links are made, changed, removed and opened, keys move blocks and turn them into other types, and a handle beside each row opens a block menu that turns, duplicates, moves and deletes the block, and a toolbar over selected text sets its marks and links it. The block menu's tunes and copy link, callout, toggle, drag and drop and replace are not built. |
| M3 Rich blocks | Not started. |
| M4 Extension API | Not started. |
| M5 Agents and collaboration | Not started. Sync by version and anchors exist in the store. |
| M6 Hardening | Not started. |
