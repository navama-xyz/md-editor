+++
title = "Files it keeps"
description = "What md-editor installs, and where it keeps your settings."
weight = 150
[params]
group = "Look up"
+++

## Your own files

md-editor never moves your notes: they stay in your folders. It keeps these files of its own, and removing md-editor leaves them in place:

| File | What |
|---|---|
| `~/.config/md-editor/settings.toml` | Your settings |
| `~/.config/md-editor/dictionary.txt` | Words you added to the spell checker |
| `~/.local/state/md-editor/` | Your last session and recent files |
| `~/.local/share/md-editor/plugins/` | Plugins you installed |
| `~/.cache/md-editor/images/` | Web pictures it downloaded for the preview |

You can delete any of them while md-editor is closed. It then starts without them.

## What the package installs

| File | What |
|---|---|
| `/usr/bin/md-editor` | The app |
| `/usr/share/applications/md-editor.desktop` | The applications menu entry |
| `/usr/share/icons/hicolor/*/apps/md-editor.*` | Icons |
| `/usr/share/licenses/md-editor/` | Licenses of the app, its fonts and its dictionary |
| `/usr/share/doc/md-editor/README.md` | A short description |
