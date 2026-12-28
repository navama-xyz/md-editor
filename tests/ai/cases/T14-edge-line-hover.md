---
id: T14
title: The hidden sidebar's edge line lights up on hover
area: layout
---

## Setup

`move_pointer` to the middle of the window, so it isn't on the line. Hide the sidebar: `press_key` `Backslash` with `{ "ctrl": true }`, then `wait` 4000 ms.

## Steps

1. Take a screenshot: the line at the left window edge is dimmed.
2. `move_pointer` onto the line, halfway down the window (x = 1).
3. `wait` 800 ms, then take a screenshot.

## Expected

- In step 1 the line is barely visible (5 %, FR-35).
- In step 3 the whole line, top to bottom, is bright yellow, and the tooltip "Click or drag to open the sidebar  Ctrl+\" shows next to the pointer.

Afterwards: `press_key` `Backslash` with `{ "ctrl": true }` to show the sidebar again.
