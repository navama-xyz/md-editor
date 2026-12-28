---
id: T07
title: The outline jumps to a heading
area: files
---

## Setup

`README.md` open. `run_command` `sidebar.tab` with `{ "tab": "outline" }`.

## Steps

1. Take a screenshot: the Outline tab lists the headings.
2. Click the heading `Code` in the outline.

## Expected

- The outline lists Project notes, Tasks, Status and Code.
- After the click, `get_state` shows the cursor on the line of `## Code` (`line` is that line's number).

Afterwards: `run_command` `sidebar.tab` with `{ "tab": "files" }`.
