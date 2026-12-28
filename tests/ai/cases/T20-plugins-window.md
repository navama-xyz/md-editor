---
id: T20
title: The Plugins window lists the MCP plugin
area: plugins
---

## Setup

md-editor as it starts in the test environment (the MCP plugin installed).

## Steps

1. `click_part` `menu_button`, take a screenshot, then click **Plugins…** in the menu.
2. Take a screenshot.

## Expected

- The ☰ menu has **Plugins…** below **Settings…**.
- The Plugins window lists "MCP server", "Version … · by NAVAMA.xyz" with the version `ai-test-env.sh up` installed, its description and a **Remove** button; the footer shows the plugin folder with **Open folder** and **Install from file…** (design 20c).
- `get_state` shows `plugins_open` true.

Afterwards: `run_command` `plugins.close`.
