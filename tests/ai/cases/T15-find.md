---
id: T15
title: Find
area: find
---

## Setup

`run_command` `file.open` with `{ "path": "$NOTES/edit/find.md" }`.

## Steps

1. `press_key` `F` with `{ "ctrl": true }`.
2. `type_text` `cat`.
3. `press_key` `F3`.

## Expected

- After step 2, `find.open` is true and `find.matches` is 2; the find bar shows "1 of 2" (or similar) and both "cat"s are highlighted.
- After step 3, the second match is the current one.

Afterwards: `press_key` `Escape` (the find bar closes, `find.open` false).
