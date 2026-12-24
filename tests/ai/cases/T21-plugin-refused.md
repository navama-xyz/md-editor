---
id: T21
title: A file that isn't a plugin is refused
area: plugins
---

## Setup

The Plugins window closed.

## Steps

1. `run_command` `plugins.install_from` with `{ "path": "$ENV/not-a-plugin.so" }`.
2. Take a screenshot.

## Expected

- The command answers `asking: false` and `refused` "This file is not a plugin (not a shared library)." (FR-39, FR-40).
- The Plugins window is open and shows that reason; no confirmation dialog appears, and the list still has only "MCP server".

Afterwards: `run_command` `plugins.close`.
