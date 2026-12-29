+++
title = "AI agents (MCP)"
description = "Let an AI agent open, write and check notes in md-editor."
weight = 130
[extra]
group = "Go further"
+++

With the MCP server plugin, an AI agent can use md-editor through the [Model Context Protocol](https://modelcontextprotocol.io): open files, type, click, take screenshots and record short videos.

![An agent writing a note](/gifs/18-mcp-agent.gif)

## Set it up

1. Download the **MCP server** plugin from the [Plugins page](@/plugins.md).
2. [Install it](@/manual/plugins.md) in md-editor.
3. Add md-editor to your agent's MCP servers:

```json
{ "mcpServers": { "md-editor": { "command": "md-editor", "args": ["--mcp"] } } }
```

The agent starts md-editor by itself and closes it when it is done. While it is connected, the status bar shows an **MCP** badge.

## What an agent can do

| Tool | What it does |
|---|---|
| `get_state` | Reads what is open: folder, file, text, selection, settings |
| `list_commands`, `run_command` | Runs md-editor's own commands, such as open, save, format and export |
| `get_layout`, `screenshot` | Finds the parts of the window, and takes a picture of it |
| `move_pointer`, `click`, `click_part`, `drag`, `scroll` | Uses the mouse |
| `type_text`, `press_key` | Uses the keyboard |
| `wait` | Pauses |
| `start_recording`, `stop_recording` | Records the window to an MP4 file |

Recording needs `ffmpeg` with an H.264 encoder.

![Typing, dragging, scrolling and taking a screenshot](/gifs/30-mcp-tools.gif)

## Let it work while you are away

md-editor answers only while its window can draw, so a locked screen pauses the agent. Give md-editor a virtual display of its own instead, for example with KDE's KWin:

```sh
XDG_CONFIG_HOME=$(mktemp -d) dbus-run-session -- \
    kwin_wayland --virtual --no-lockscreen --socket md-editor-agent &
```

> **On a KDE desktop, keep `dbus-run-session`.** Without it, stopping this KWin can switch off your desktop's own shortcuts, such as Alt+Tab.

Then point the agent's md-editor at that display:

```json
{ "mcpServers": { "md-editor": {
    "command": "md-editor", "args": ["--mcp"],
    "env": { "WAYLAND_DISPLAY": "md-editor-agent", "WGPU_BACKEND": "vulkan" } } } }
```
