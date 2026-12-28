---
id: T13
title: Dragging the sidebar closed, and opening it again
area: layout
---

## Setup

The sidebar shown, 240 points wide.

## Steps

1. `drag` the `sidebar_edge` to x = 100, but take a screenshot before letting go if your client allows; otherwise drag and let go.
2. `wait` 400 ms, then `get_state` and `get_layout`.
3. `click_part` `sidebar_edge_line`.
4. `wait` 400 ms, then `get_state`.
5. `press_key` `Backslash` with `{ "ctrl": true }`, `wait` 400 ms, `get_state`; then press it again.

## Expected

- While dragging, the sidebar follows the pointer below 240 points (FR-31).
- After step 2, `sidebar.shown` is false and `get_layout` has `sidebar_edge_line` instead of `sidebar` (it slid closed, FR-37).
- After step 4, `sidebar.shown` is true and `sidebar.width` is 240, the width it had.
- In step 5, Ctrl+\ hides the sidebar, and pressing it again shows it.
