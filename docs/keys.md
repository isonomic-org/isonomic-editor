# Keys and pointer

"Command" below is Command on macOS and Control elsewhere. "Word key" is Option on macOS and Control elsewhere.

## Moving and selecting

Add Shift to any of these to select as it moves.

| Key | Does |
|---|---|
| Left, Right | One character; at a block's edge, into the next block |
| Up, Down | One line as it is drawn; from the last line, into the next block |
| Home, End | Start or end of the line as it is drawn |
| Word key with Left or Right | Start of the word before, or end of the word after |
| Command with Up or Down (macOS); Control with Home or End (elsewhere) | Start or end of the document |
| Command with A | Select the block's text; pressed again, the block, and then more each time up to everything |

## Editing

| Key | Does |
|---|---|
| Enter | Split the block; in an empty list item, lift it out, then turn it into a paragraph. In a compact editor that submits, Enter submits and changes nothing |
| Shift with Enter | Split the block, in a compact editor that submits too |
| Backspace, Delete | Remove a character; at a block's start, Backspace unwraps the block before it joins the one above |
| Word key with Backspace or Delete | Remove a word (Option does this everywhere) |
| Command with Backspace or Delete (macOS); Control and Shift with them (elsewhere) | Remove to the start or end of the line as it is drawn; a selection is removed as it is |
| Tab, Shift with Tab | Indent or outdent the block |
| Command with B, I, U | Bold, italic, underline |
| Command with Shift and X | Strike |
| Command with E | Code |
| Command with Shift and H | Highlight |
| Command with C, X, V | Copy, cut and paste; what is copied is Markdown, with the blocks themselves attached, so a paste in this editor keeps everything (text color too), with new IDs |
| Command with Shift and V | Paste as plain text: no Markdown is read, each line is a paragraph |
| Command with Z, Shift with Command and Z | Undo and redo |

## Typed at the start of a paragraph

| Type | Makes |
|---|---|
| `# `, `## `, `### ` | A heading of level 1, 2 or 3 |
| `- ` or `* ` | A bulleted item |
| `1. ` | A numbered item |
| `[] ` or `[ ] `, `[x] ` | A to-do, unticked or ticked |
| `> ` | A quote |
| ` ``` ` | A code block |
| `---` | A divider |

## The insert menu

Type `/` at the start of a block of text, or after a space. Keep typing to narrow the list.

| Key | Does |
|---|---|
| Up, Down | Step through the list, around the ends |
| Enter, or a click on an entry | Turn the block into that type |
| Escape | Close the menu and keep what was typed |

## Whole blocks

| Key | What it does |
|---|---|
| Escape, while dragging blocks by a handle | Put them back where they were |
| Escape | Select the blocks the text selection is in (after closing a menu or the search) |
| Up, Down, with blocks selected | Select the block above or below instead; with Shift, move the selection's far end: away from where it started it grows, back towards it it shrinks |
| Command-Enter (Control-Enter off macOS) | Collapse or open the toggle the caret is in |
| Option-Shift-Up, Option-Shift-Down (Alt off macOS) | Move the selected blocks, with what is nested in them, up or down among their siblings |
| Command-Option-0 (Control-Alt off macOS) | Turn the selected blocks into text |
| Command-Option-1, 2, 3 | Heading 1, 2, 3 |
| Command-Option-4, 5, 6 | To-do, bulleted item, numbered item |
| Command-Option-7, 8 | Quote, code |

## The block menu and the format toolbar

| Key | What it does |
|---|---|
| Up, Down, in the block menu | Move through its rows, around the ends |
| Enter, in the block menu | Do the row moved to; with none moved to, close the menu |
| Option-F10 (Alt-F10 off macOS), with text selected | Give the keys to the format toolbar |
| Left, Right, Enter, in the toolbar | Move through its buttons, around the ends, and press one. Color takes the keys into its row of colors |
| Escape, in the toolbar | Close the row of colors, then give the keys back to the text |

## Links

| Key or gesture | What it does |
|---|---|
| Command-K (Control-K off macOS) | Open the link bar for the selection; for a caret, for the link it is in, else for the word it is in |
| Enter, in the bar | Point the text at the address typed; an empty address takes the link away |
| Escape, in the bar | Close the bar and change nothing |
| Command-click on a link | Go to the block, if it is a link to a block of this document; otherwise open it, if it is a web or mail address. A plain click only places the caret |

## Tables

With the caret in a cell, every key not listed here works as in a paragraph: typing, marks, word and line motion, deletion inside the text, links and find.

| Key | Does |
|---|---|
| Tab | Caret to the end of the next cell, row by row; in the last cell, add a row and go to its first cell |
| Shift with Tab | Caret to the end of the cell before; in the first cell, nothing |
| Enter | Caret to the end of the cell below. In the last row: add a row, unless the last row is empty and not the only one; then remove it and go to the block after the table |
| Shift with Enter | A line break in the cell |
| Left, Right | At the start or end of the cell's text, to the cell before or after; out of the first or last cell, to the block before or after the table |
| Up, Down | On the cell's first or last line, to the cell above or below; out of the first or last row, to the block above or below |
| Backspace at the start, Delete at the end | Nothing: cells never join |
| Click in a cell | Place the caret there; in an empty table, add its first row and column |

## Find

| Key | What it does |
|---|---|
| Command-F (Control-F off macOS) | Open the search bar, looking for the selected text if the selection is inside one block or one table cell |
| Typing in the bar | Look for the text, ignoring case, and select the first match at or after the selection |
| Enter, Command-G | Go to the next match, round to the first after the last |
| Shift-Enter, Command-Shift-G | Go to the match before |
| Enter, in the replace field | Replace the selected match and go to the next; with none selected, select the next first |
| Replace, Replace all | The same, or every match at once as one undo step; each replacement keeps the marks of what it replaces |
| Escape | Close the bar; the last match stays selected |

Every match is shaded while the bar is open, and the bar says which one is selected and how many there are. Matches are looked for again after each edit. In a table, matches are found in its cells, row by row and then column by column; while a table just opened is still being read, the bar says it is searching, and the count grows until every cell is read. The match the keys go to is always the next one in the document. To be sure of that, a search that finds nothing in the rows read so far reads the rest of the document before it says so, which in a large table just opened takes a moment; an empty search reads nothing.

## Pointer

| Gesture | Does |
|---|---|
| Click | Place the caret; with Shift, extend the selection to there |
| Drag | Select; held above or below the text, scroll that way |
| Double click | Select the word |
| Triple click | Select the block's text |
| Drag a block's handle | Move the block, or the selected blocks it is among, to where the line shows; one undo step. A press without a drag opens the block menu |
| Click a to-do's checkbox | Tick or untick it |
| Wheel, scrollbar | Scroll |
