---
id: T32
title: Make a new file
area: files
---

## Setup

The `notes` folder is open. `run_command` `sidebar.tab` with `{ "tab": "files" }`, and `file.open` with `$NOTES/docs/guide.md`.

## Steps

1. `press_key` `N` with `{ "ctrl": true }`, then `type_text` "guide". `wait` 300 ms and take a `screenshot`.
2. `press_key` `Enter`, then `get_state`.
3. `type_text` "-two", then `press_key` `Enter`. `wait` 400 ms, then `get_state`.
4. `type_text` "# Two", then `get_state`.
5. `press_key` `N` with `{ "ctrl": true }`, `type_text` "never", then `press_key` `Escape`. `wait` 300 ms and take a `screenshot`.

## Expected

- After step 1, a box with a red border in the `docs` folder reads `guide.md`, with "guide.md already exists here" below it, clear of the rows around it.
- After step 2, `file` still ends in `docs/guide.md` and its text hasn't changed.
- After step 3, `file` ends in `docs/guide-two.md` and `text` is empty.
- After step 4, `text` is exactly `# Two`, with no empty line before it.
- After step 5, the box is gone and there is no `never.md` in the sidebar.

Afterwards: `file.open` `$NOTES/README.md`, and delete `$NOTES/docs/guide-two.md` if you can.
