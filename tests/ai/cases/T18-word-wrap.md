---
id: T18
title: Word wrap on and off
area: settings
---

## Setup

`README.md` open in Editor view (`run_command` `view.set` with `{ "view": "editor" }`). Note `settings.word_wrap`.

## Steps

1. `press_key` `Z` with `{ "alt": true }`.
2. Take a screenshot.
3. `press_key` `Z` with `{ "alt": true }` again.

## Expected

- After step 1, `word_wrap` is the opposite of before; after step 3 it is back.
- With wrap off, long lines run past the editor's right edge instead of wrapping.

Afterwards: `view.set` `split`.
