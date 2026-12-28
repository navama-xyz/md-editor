---
id: T22
title: Installing a plugin asks first
area: plugins
---

## Setup

The Plugins window closed. The installed plugin's file is `$ENV/data/md-editor/plugins/mcp.so`.

## Steps

1. `run_command` `plugins.install_from` with `{ "path": "$ENV/data/md-editor/plugins/mcp.so" }`.
2. Take a screenshot.
3. Click **Cancel**.

## Expected

- The command answers `asking: true`.
- The "Install plugin?" dialog shows "MCP server", "Version 0.1.0 · by NAVAMA.xyz", the description, the yellow warning that a plugin runs its own code, "Replaces version 0.1.0, installed now." and the file name (design 20d).
- After Cancel, the dialog is gone and nothing changed: the list still has "MCP server".

Afterwards: `run_command` `plugins.close`.
