---
id: T11
title: The editor/preview separator can't be dragged
area: layout
---

## Setup

Split view. Note the `editor` and `preview` widths from `get_layout`.

## Steps

1. `drag` from the separator (the right edge of `editor`, halfway down) 200 points to the right.

## Expected

- `get_layout` shows the same `editor` and `preview` widths as before (FR-30).
- The pointer never shows a resize cursor over the separator, and it doesn't turn yellow (screenshot during the drag if you can).
