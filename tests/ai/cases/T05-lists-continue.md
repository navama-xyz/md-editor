---
id: T05
title: Lists continue on Enter
area: editing
---

## Setup

`run_command` `file.open` with `{ "path": "$NOTES/edit/lists.md" }`, then `editor.select` at the end of the text.

## Steps

1. `type_text` `- first`, then `press_key` `Enter`.
2. `type_text` `second`, then `press_key` `Enter`.
3. `press_key` `Enter` again (on the empty item): its `- ` goes away.
4. `press_key` `Enter` once more, for a blank line, so the next text isn't part of the last item.
5. `type_text` `after the list`.

## Expected

- `text` ends with:
  ```
  - first
  - second

  after the list
  ```
  (the empty item ended the list, FR-20).
- The preview shows a two-item bullet list followed by the paragraph.
