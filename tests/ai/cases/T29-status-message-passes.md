---
id: T29
title: A status bar message goes away by itself
area: export
---

## Setup

`README.md` open and saved.

## Steps

1. `run_command` `export.docx` with `{ "path": "$ENV/out/message.docx" }`, then `get_state` at once.
2. `wait` 11000 ms, then `get_state` and take a screenshot.

## Expected

- After step 1, `notice` starts with "Exported to".
- After step 2, `notice` is null and the status bar says "Saved".
