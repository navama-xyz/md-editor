---
id: T33
title: The file list's right-click menu
area: files
---

## Setup

The `notes` folder is open. `run_command` `sidebar.tab` with `{ "tab": "files" }`, and `file.open` with `$NOTES/README.md`.

To right-click, use `click` with `"button": "secondary"`. Take a `screenshot` after each right-click to find the menu's rows. Trash uses the test environment's own trash (`$AI_TEST_DIR/data/Trash`).

## Steps

1. Right-click the `docs` folder and take a `screenshot`.
2. Click **New Folder**, `type_text` "t33", then `press_key` `Enter`.
3. Right-click `t33` and click **New File**. `type_text` "soup", then `press_key` `Enter`. `type_text` "# Soup", then `get_state`.
4. At once, right-click `t33` and click **Rename**. `type_text` "t33-b", then `press_key` `Enter`. `wait` 3000 ms, then `get_state`.
5. Right-click `t33-b` and click **Delete**. Take a `screenshot`, `press_key` `Enter`, then take another.
6. Right-click `soup.md` and click **Trash**. `wait` 300 ms, `get_state`, and take a `screenshot`.
7. Right-click `t33-b`, click **Delete**, then click the red **Delete** button. Take a `screenshot`.
8. Right-click the empty space below the list and take a `screenshot`. `press_key` `Escape`.

## Expected

- After step 1, the menu has New File, New Folder, Rename, Trash and Delete (red), and `docs` has a yellow outline.
- After step 3, `file` ends in `docs/t33/soup.md` and `text` is `# Soup`.
- After step 4, `file` ends in `docs/t33-b/soup.md`, `text` is still `# Soup` and nothing is unsaved.
- In step 5, a window asks "Delete the folder t33-b?" and says 1 note is deleted for good. `Enter` closes it and the folder is still there.
- After step 6, `file` is null, the status bar says "Moved soup.md to the trash", and the editor says "Select a Markdown file in the sidebar."
- After step 7, `t33-b` is gone from the list.
- After step 8, Rename, Trash and Delete are greyed out.

Afterwards: `file.open` `$NOTES/README.md`.
