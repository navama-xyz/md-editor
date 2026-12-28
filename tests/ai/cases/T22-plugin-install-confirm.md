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
- The "Install plugin?" dialog shows "MCP server", "Version … · by NAVAMA.xyz" with the version `ai-test-env.sh up` installed, the description, the yellow warning that a plugin runs its own code, "Replaces version …, installed now." with the same version and the file name (design 20d).
- After Cancel, the dialog is gone and nothing changed: the list still has "MCP server".

Afterwards: `run_command` `plugins.close`.
