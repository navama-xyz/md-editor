---
id: T36
title: A big note stays small in memory
area: editor
---

## Setup

Make a 1 MB note, `$NOTES/big.md`: 11000 times the lines "## Section N", an empty line, "Line **N** of a big note, with some text to scroll past.", an empty line, "- item N" and an empty line. Find md-editor's process id, to read its memory from `/proc/<pid>/smaps_rollup` (the `Anonymous` line).

## Steps

1. `run_command` `file.open` with `$NOTES/big.md`, `wait` 3000 ms, read the memory and take a `screenshot`.
2. `click` in the text. 10 times: `type_text` "word ", `click` in another line, `wait` 1300 ms. Then read the memory.
3. `press_key` `A` with `{ "ctrl": true }`, take a `screenshot`, `press_key` `ArrowLeft`, `wait` 2500 ms and read the memory.
4. `press_key` `Z` with `{ "ctrl": true }` 10 times, `wait` 300 ms after each, then `get_state`.
5. `press_key` `End` with `{ "ctrl": true }`, `wait` 1000 ms and take a `screenshot`.

## Expected

- The memory stays under 150 MB in steps 1, 2 and 3.
- The text is drawn in every screenshot, with line numbers; after step 3 all of it on screen is selected.
- After step 4, the cursor is where the first word was typed, not at the start of the note, and `text` has no "word " that was typed: every edit was its own undo step.
- After step 5, the last lines of the note are on screen.

Afterwards: delete `$NOTES/big.md`.
