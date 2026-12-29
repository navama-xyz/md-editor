---
id: T34
title: One row is marked in the file list
area: files
---

## Setup

The `notes` folder is open. `run_command` `sidebar.tab` with `{ "tab": "files" }`, and `file.open` with `$NOTES/README.md`.

A marked row has a grey background and a yellow line at its left end. Move the pointer away (`move_pointer` to 640, 600) before each `screenshot`, because the row under the pointer is lighter too.

## Steps

1. Take a `screenshot`.
2. `click` the `docs` folder and take a `screenshot`. Then `get_state`.
3. `click` `README.md` and take a `screenshot`.
4. `click` the `notes` folder at the top twice and take a `screenshot`.
5. `file.open` `$NOTES/docs/guide.md` and take a `screenshot`.

## Expected

- After step 1, only `README.md` is marked.
- After step 2, only `docs` is marked, it has opened or closed, and `README.md` looks like the other notes. `file` still ends in `README.md`.
- After step 3, only `README.md` is marked, though it was open already.
- After step 4, only `notes` is marked.
- After step 5, only `guide.md` is marked.

Afterwards: `file.open` `$NOTES/README.md`.
