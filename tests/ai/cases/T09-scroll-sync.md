---
id: T09
title: Editor and preview scroll together
area: preview
---

## Setup

`run_command` `file.open` with `{ "path": "$NOTES/long.md" }`, in Split view.

## Steps

1. Take a screenshot.
2. `scroll` over the editor (the middle of the `editor` part from `get_layout`) with `dy: -1500`.
3. `wait` 500 ms, then take a screenshot.
4. Make a big note, `$NOTES/big.md`: 11000 times the lines "## Section N", an empty line, "Line **N** of a big note, with some text to scroll past.", an empty line, "- item N" and an empty line. Open it.
5. `scroll` over the editor with `dy: -400000`, `wait` 1500 ms, then take a screenshot.
6. `scroll` over the preview with `dy: -100000`, `wait` 1500 ms, then take a screenshot.

## Expected

- After step 3, both the editor and the preview show the same part of the document (the same "Section" headings near the top of both), and neither still shows "Section 1".
- After steps 5 and 6, the editor and the preview show the same section, give or take one.

Afterwards: delete `$NOTES/big.md`.
