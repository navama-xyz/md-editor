+++
title = "Plugins"
description = "Add features to md-editor, and remove them again."
weight = 120
[extra]
group = "Go further"
+++

A plugin is a single file, ending in `.so`, that adds a feature. The first one is the [MCP server](@/manual/ai-agents.md), which lets AI agents use md-editor.

![Installing and removing a plugin](/gifs/16-plugins.gif)

## Install

1. Download a plugin from the [Plugins page](@/plugins.md).
1. Open **☰ menu → Plugins…**, then click the **Install from file…** button.
1. Pick the `.so` file. md-editor shows its name, version and author without running it.
1. If that is what you expected, click **Install**.

> **Only install plugins you trust.** A plugin runs its own code with the same rights as you have.

To update a plugin, install the newer file the same way.

## Remove

Click **Remove** next to the plugin. This deletes its file from `~/.local/share/md-editor/plugins`.
