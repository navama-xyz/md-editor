---
id: T03
title: Typing, and autosave
area: editing
---

## Setup

`run_command` `file.open` with `{ "path": "$NOTES/edit/typing.md" }`.

## Steps

1. `run_command` `editor.select` with `start` at the end of the text (its length in characters, from `text` in `get_state`).
2. `type_text` with `{ "text": "\nHello from the test." }`.
3. `get_state` at once.
4. `wait` 3000 ms, then `get_state` again.

## Expected

- After step 3, `text` ends with `Hello from the test.` and `unsaved` lists `typing.md`; the status bar says "Unsaved changes".
- After step 4, `unsaved` is empty and the status bar says "Saved" (autosave, FR-06).
