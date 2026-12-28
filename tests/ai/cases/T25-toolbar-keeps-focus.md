---
id: T25
title: A toolbar button keeps the selection and the focus
area: editing
---

## Setup

`run_command` `file.open` with `{ "path": "$NOTES/edit/toolbar.md" }`. Note `text` from `get_state`.

## Steps

1. Select the word `word` (`run_command` `editor.select` with its character range).
2. Click the **B** button in the toolbar, then `get_state`.
3. `press_key` `Z` with `{ "ctrl": true }`, then `get_state`. Don't click into the text first.
4. Select `word` again, click the **•** (bullet list) button, then `type_text` `typed`.

## Expected

- After step 2, `text` contains `**word**`, and `selection` still covers `word`.
- After step 3, `text` is what it was in Setup.
- After step 4, the last line of `text` is `typed`: the typing replaced the selected list line.
