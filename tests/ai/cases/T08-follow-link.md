---
id: T08
title: A link in the preview opens the other file
area: preview
---

## Setup

`README.md` open in Split view.

## Steps

1. In the preview, click the link "the guide".

## Expected

- `get_state` shows `file` ending in `docs/guide.md`.
- The preview shows the heading "Guide".

Afterwards: `run_command` `file.open` with `{ "path": "$NOTES/README.md" }`.
