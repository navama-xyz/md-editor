---
id: T10
title: Split, Editor and Preview views
area: layout
---

## Setup

`README.md` open in Split view.

## Steps

1. `click_part` `view_editor`.
2. `click_part` `view_preview`.
3. `press_key` `Num1` with `{ "ctrl": true, "alt": true }`.
4. `press_key` `Num2` with `{ "ctrl": true, "alt": true }`.
5. `click_part` `view_split`.

## Expected

- After step 1, `view` is `editor`; `get_layout` has `editor` but no `preview`.
- After step 2, `view` is `preview`; `get_layout` has `preview` but no `editor`.
- After step 3, `view` is `split`, after step 4 `editor`, after step 5 `split`.
- In Split view the editor and the preview are equally wide (`get_layout`: their widths differ by at most 1 point), with a thin line between them.
