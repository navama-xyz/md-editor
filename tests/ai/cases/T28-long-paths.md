---
id: T28
title: Long paths in the Settings and Plugins windows
area: settings
---

## Setup

md-editor as it starts in the test environment, whose folders have long paths.

## Steps

1. `run_command` `settings.open`. Take a screenshot.
2. `move_pointer` onto the path in the footer, `wait` 1000 ms, then take a screenshot.
3. `run_command` `settings.close`, then `plugins.open`, and do the same with the path in that footer.

## Expected

- In both windows the path ends in "…" before the buttons, and the path and the buttons are easy to read.
- With the pointer on it, a tooltip shows the full path: `$ENV/config/md-editor/settings.toml` in Settings, `$ENV/data/md-editor/plugins` in Plugins.

Afterwards: `run_command` `plugins.close`.
