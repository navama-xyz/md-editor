---
id: T35
title: Links are updated after a rename
area: files
---

## Setup

The `notes` folder is open. `run_command` `sidebar.tab` with `{ "tab": "files" }`, and `file.open` with `$NOTES/README.md`, which links to `docs/guide.md`.

To right-click, use `click` with `"button": "secondary"`, and take a `screenshot` to find the menu's rows.

## Steps

1. Right-click the `docs` folder and click **Rename**. `type_text` "manual", `press_key` `Enter`, `wait` 500 ms and take a `screenshot`.
2. `press_key` `Escape`, then `get_state`.
3. Right-click `manual`, click **Rename**, `type_text` "docs", `press_key` `Enter`, `wait` 500 ms and take a `screenshot`.
4. Right-click `docs`, click **Rename**, `type_text` "manual", `press_key` `Enter` and `wait` 500 ms. `press_key` `Enter`, `wait` 300 ms, then `get_state`.
5. `click` in the text, `press_key` `Z` with `{ "ctrl": true }`, then `get_state`.

## Expected

- After step 1, a window asks "Update 1 link to manual?" and names `README.md`.
- After step 2, `text` still has `docs/guide.md`, and `notice` is "Renamed to manual".
- After step 3, no window opens: nothing links to `manual`.
- After step 4, `text` has `manual/guide.md`, nothing is unsaved, and `notice` is "Updated 1 link in 1 note".
- After step 5, `text` has `docs/guide.md` again.

Afterwards: rename `manual` back to `docs`, answer the question if there is one, and check that `README.md` links to `docs/guide.md`.
