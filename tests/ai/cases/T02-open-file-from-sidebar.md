---
id: T02
title: Open a file from the sidebar
area: files
---

## Setup

The `notes` folder is open (as on start). `run_command` `sidebar.tab` with `{ "tab": "files" }`.

## Steps

1. In the Files tab, click the `docs` folder to expand it.
2. Click `guide.md`.

## Expected

- `get_state` shows `file` ending in `docs/guide.md`.
- The path bar above the editor reads `notes / docs / guide.md`.
- The preview shows the heading "Guide".
