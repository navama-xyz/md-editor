---
id: T16
title: Replace all with a regular expression
area: find
---

## Setup

`run_command` `file.open` with `{ "path": "$NOTES/edit/find.md" }`.

## Steps

1. `press_key` `H` with `{ "ctrl": true }`: find and replace open.
2. In the find bar, turn on regular expressions (the `.*` button) and type `Item \d+` in the find field.
3. Click the replace field and type `Item N`.
4. Click **Replace all**.

## Expected

- After step 2, `find.matches` is 3.
- After step 4, `text` contains `Item N, Item N, Item N.` and nothing else in the file changed.
- One Ctrl+Z (`press_key` `Z` with `{ "ctrl": true }`, in the editor) brings back `Item 1, Item 22, Item 333.` (Replace all is one undo step).

Afterwards: turn regular expressions off again and press `Escape`.
