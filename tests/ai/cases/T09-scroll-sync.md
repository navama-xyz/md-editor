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

## Expected

- After step 3, both the editor and the preview show the same part of the document (the same "Section" headings near the top of both), and neither still shows "Section 1".
