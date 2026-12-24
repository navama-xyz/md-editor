---
id: T01
title: Open a folder
area: files
---

## Setup

md-editor as it starts in the test environment.

## Steps

1. `run_command` `folder.open` with `{ "path": "$NOTES/docs" }`.
2. Take a screenshot.
3. `run_command` `folder.open` with `{ "path": "$NOTES" }`.

## Expected

- After step 1, `get_state` shows `folder` ending in `notes/docs`, and the sidebar's Files tab lists `guide.md`.
- After step 3, `folder` ends in `notes`, and the Files tab lists `docs`, `edit`, `long.md` and `README.md`.
