---
id: T30
title: Deleting the end of a match at the end of the file
area: find
---

## Setup

`run_command` `file.open` with `{ "path": "$NOTES/edit/typing.md" }`. Before 0.1.3 this used up all memory: run md-editor with a memory limit when testing an older version.

## Steps

1. `run_command` `editor.select` with `start` at the end of the text, then `type_text` ` cat`.
2. `press_key` `F` with `{ "ctrl": true }` and `type_text` `cat`.
3. Click in the empty space below the text, then `press_key` `Backspace`.

## Expected

- After step 2, `find.matches` is 1.
- After step 3, md-editor still answers, `text` ends with ` ca` and `find.matches` is 0.

Afterwards: press `Escape`, and undo until the text is as it was.
