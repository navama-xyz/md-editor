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
5. `press_key` `Z` with `{ "ctrl": true }` right away, without clicking anywhere first.
6. Click **Replace all** again, click into the editor's text, `wait` 1500 ms, then `press_key` `Z` with `{ "ctrl": true }` once.
7. `press_key` `Z` with `{ "ctrl": true, "shift": true }` (redo), then `Z` with `{ "ctrl": true }`.
8. Click **Replace**, take a screenshot, then click **Replace** again.
9. `press_key` `Z` with `{ "ctrl": true }`.

## Expected

- After step 2, `find.matches` is 3.
- After step 4, `text` contains `Item N, Item N, Item N.` and nothing else in the file changed.
- After step 5, `text` has `Item 1, Item 22, Item 333.` again: Replace all is one undo step.
- After step 6 too: the click in between doesn't cost an extra Ctrl+Z.
- In step 7 the redo brings `Item N, Item N, Item N.` back, md-editor keeps answering, and the undo restores the text.
- In step 8 the first click selects a match without changing `text`; the find bar shows which one, for example "2 of 3". The second click replaces only that match.
- After step 9, `text` is what it was in Setup.

Afterwards: turn regular expressions off again and press `Escape`.
