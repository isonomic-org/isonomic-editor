# Keys and pointer

"Command" below is Command on macOS and Control elsewhere. "Word key" is Option on macOS and Control elsewhere.

## Moving and selecting

Add Shift to any of these to select as it moves.

| Key | Does |
|---|---|
| Left, Right | One character, over the one drawn on that side, whichever way the text reads; at a block's edge, into the next block. In a block that reads right to left, Left goes on and Right goes back |
| Up, Down | One line as it is drawn; from the last line, into the next block |
| Home, End or Command with Left or Right on macOS | Start or end of the line as it is drawn; in text with right-to-left characters, of the block's text |
| Word key with Left or Right | Start of the word before, or end of the word after |
| Command with Up or Down (macOS); Control with Home or End (elsewhere) | Start or end of the document |
| Command with A | Select the block's text; pressed again, the block, and then more each time up to everything |

## Editing

| Key | Does |
|---|---|
| Enter | In code, start a line with the same leading spaces and tabs up to the caret. Elsewhere, split the block; in an empty list item, lift it out, then turn it into a paragraph. In a compact editor that submits, Enter submits and changes nothing |
| Shift with Enter | Split the block, in a compact editor that submits too |
| Backspace, Delete | Remove a character; at a block's start, Backspace unwraps the block before it joins the one above |
| Word key with Backspace or Delete | Remove a word (Option does this everywhere) |
| Command with Backspace or Delete (macOS); Control and Shift with them (elsewhere) | Remove to the start or end of the line as it is drawn; a selection is removed as it is |
| Tab, Shift with Tab | Indent or outdent the block. Inside a code block: with a caret, Tab puts two spaces at the caret; with a range, it indents every line the range touches by two spaces; Shift with Tab takes up to two spaces from the start of each of those lines. The code block stays where it is |
| Command with B, I, U | Bold, italic, underline |
| Command with Shift and X | Strike |
| Command with E | Code |
| Command with Shift and H | Highlight |
| Command with Shift and E | Turn the selected text into an inline equation, or an equation beside the caret back into its source |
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
| Enter, with one text block selected | Put the caret at the start of its text |
| Up, Down, with blocks selected | Select the block above or below instead; with Shift, move the selection's far end: away from where it started it grows, back towards it it shrinks |
| Command-Enter (Control-Enter off macOS) | Collapse or open the toggle the caret is in |
| Option-Shift-Up, Option-Shift-Down (Alt off macOS) | Move the selected blocks, with what is nested in them, up or down among their siblings |
| Command-Option-0 (Control-Alt off macOS) | Turn the selected blocks into text |
| Command-Option-1, 2, 3 | Heading 1, 2, 3 |
| Command-Option-4, 5, 6 | To-do, bulleted item, numbered item |
| Command-Option-7, 8 | Quote, code |

## Synced blocks

| Key | What it does |
|---|---|
| Enter, on a selected synced block | Put the caret in it |
| Left, Right, Up, Down, at its edge | Go into it from the text beside it, or out to that text |
| Shift with an arrow, past its edge | Select the synced block |
| Escape, inside it | Select the block with the caret, then the synced block |

## The block menu and the format toolbar

| Key | What it does |
|---|---|
| Command with / (Control with / off macOS) | Open the block menu of the block the caret is in, beside it, with the keys on its first row. A code block's menu starts with Language and a callout's with Icon |
| Up, Down, in the block menu | Move through its rows, around the ends |
| Enter, in the block menu | Do the row moved to; with none moved to, close the menu |
| Option-F10 (Alt-F10 off macOS), with text selected | Give the keys to the format toolbar |
| Left, Right, Enter, in the toolbar | Move through its buttons, around the ends, and press one. Color takes the keys into its row of colors |
| Escape, in the toolbar | Close the row of colors, then give the keys back to the text |
| Up, Down, Left, Right, in a code block's languages or a callout's icons | Move through the choices, around the ends; the keys start on the block's own. The choice they are on has a ring and is announced |
| Enter, in a code block's languages or a callout's icons | Take the choice the keys are on, as one undo step, and close the list |
| Escape, in either list | Close it and change nothing |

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
| Home, End | Start or end of the line as it is drawn, in the cell; in text with right-to-left characters, of the cell's text |
| Backspace at the start, Delete at the end | Nothing: cells never join |
| Command with A | The cell's text; pressed again, every cell of the table; and then the document |
| Click in a cell | Place the caret there; in an empty table, add its first row and column |

### Selecting cells

| Key or gesture | Does |
|---|---|
| Shift with Left, Right, Up, Down, a word move, Home or End | Grow the selection in the cell's text; where it would leave the cell, select this cell and the next one that way, then grow or shrink the block of cells, up to the table's edge |
| Shift-click in a cell | Select the cells from the caret to the one clicked |
| Drag from a cell | Select its text; once the pointer is in another cell, the cells from the first to that one; once it leaves the table, the table and the blocks up to the pointer |
| Double click, triple click in a cell | Select the word, or the cell's text |
| Shift with an arrow from outside a table, or a drag from outside onto it | Take the table whole, and end past it |
| Escape | Lift a cell's text to the cell; then, or from cells, to the table as a block |
| Arrows, with cells selected | Select the cell beside, instead |
| Enter, with cells selected | Caret to the end of the last cell selected |
| Tab, Shift with Tab, with cells selected | Go to the next or the previous cell |
| Backspace, Delete, with cells selected | Empty them, and keep the rows and columns; one undo step |
| Typing, with cells selected | Replace the text of the cell the selection started in with what is typed, and put the caret there |
| A mark key such as Command with B, with cells selected | Mark or unmark all their text, as one undo step |

Keys that act on whole blocks (indent, move, turn into) do nothing while cells are selected; press Escape until the table is selected as a block.

### Copy and paste in a table

| Key | Does |
|---|---|
| Command with C | With cells selected, copy them as a table of their own: the selected rows and columns, with their widths and alignment, and the header row or column only when the first one is among them. The text on the clipboard is that table in Markdown |
| Command with X | The same, then empty the cells; no row or column goes; one undo step |
| Command with V | Put a table, or text with tabs (lines are rows, tabs go between cells), in cell by cell, right and down from the caret's cell or the top left selected cell, replacing their text and adding rows and columns at the end where it is larger. Other text goes into the cell as text. One undo step; a paste past a limit changes nothing |
| Command with Shift and V | Put the text into the cell as written |

### Widths, scrolling, grips and drags

A column with a set width is that many rems wide; the others share the rest of the row, six rems at the least. A table wider than its row scrolls sideways.

| Gesture | Does |
|---|---|
| Sideways wheel or swipe over the table | Scroll the table sideways. Over a table that fits, the wheel goes on to what holds the editor |
| Shift with the upright wheel over the table | Scroll the table sideways |
| Scrollbar along the table's bottom edge | Scroll the table sideways. The caret moving to a cell out of view scrolls to it as well |
| Command-Option-R or Command-Option-C on macOS, Control-Alt-R or Control-Alt-C elsewhere | Open the row or column menu for the current cell or selected cells. Enter runs the focused command. Escape closes the menu |
| A grip, left of a row or over a column | Select the row or column; with Shift, extend from the ones selected. Letting go opens its menu |
| Up, Down, Enter, in a row or column menu | Move through its rows, around the ends, and do the row moved to; with none moved to, close the menu |
| Drag a grip a quarter of a rem or more | Move the selected rows or columns to where the line shows; past the view's top or bottom, or the table's sides, it scrolls; one undo step |
| Escape, while dragging rows or columns by a grip | Put them back where they were |
| Drag the border right of a column | Set the column's width, from 2 to 60 rems; one undo step a drag |
| Double click on that border | Clear the width |
| The bars under the last row and right of the last column | Add a row or a column |

Grips, bars and menus show only in an editor where blocks can be edited, not in a read-only or compact one.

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
