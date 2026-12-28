---
id: T04
title: Bold with the toolbar, italic with a shortcut
area: editing
---

## Setup

`run_command` `file.open` with `{ "path": "$NOTES/edit/format.md" }`.

## Steps

1. Select the word `bold` in the line `make this bold` (`editor.select` with its character range; `text` from `get_state` shows where it is).
2. Click the **B** button in the toolbar.
3. Select the word `italic` in the line `make this italic`.
4. `press_key` `I` with `{ "ctrl": true }`.

## Expected

- `text` contains `make this **bold**` and `make this *italic*`.
- The preview shows "bold" in bold and "italic" in italics.
