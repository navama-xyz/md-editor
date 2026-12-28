---
id: T27
title: Dragging the hidden sidebar open
area: layout
---

## Setup

The sidebar shown, 240 points wide. Hide it: `press_key` `Backslash` with `{ "ctrl": true }`, then `wait` 400 ms.

## Steps

1. `drag` from the line at the left window edge (x = 1, halfway down the window) 300 points to the right, to x = 301.
2. `wait` 400 ms, then `get_state`.

## Expected

- After step 2, `sidebar.shown` is true and `sidebar.width` is 300: the edge stayed under the pointer.

Afterwards: `drag` the `sidebar_edge` to x = 240.
