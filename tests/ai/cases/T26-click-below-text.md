---
id: T26
title: Clicking below the text puts the caret at its end
area: editing
---

## Setup

`run_command` `file.open` with `{ "path": "$NOTES/edit/short.md" }`, then `editor.select` with `{ "start": 0 }`.

## Steps

1. Click in the empty space of the editor, well below the last line (`editor` in `get_layout`; for example 40 points above its bottom), then `get_state`.
2. `type_text` `at the end`.

## Expected

- After step 1, `cursor` is at the end of the text.
- After step 2, `text` ends with `at the end`.
- The text starts at the top of the editor, as in any other file (screenshot).
