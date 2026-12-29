+++
title = "Settings"
description = "Fonts, text size, word wrap and the settings file."
weight = 100
[extra]
group = "Make it yours"
+++

Open **Settings** from the ☰ menu or with <kbd>Ctrl+,</kbd>. Changes show at once and are saved by themselves.

![Changing settings](/gifs/13-settings.gif)

| Setting | What it changes |
|---|---|
| Font | The editor's font, from the monospace fonts on your system. Hack is built in. |
| Font size | The size of the text you write, from 10 to 24 |
| Word wrap | Long lines continue on the next row. <kbd>Alt+Z</kbd> switches it too. |
| Text size | The size of the preview, from 11 to 24 |
| Spell check | On or off, and its [language](@/manual/spell-check.md) |

**Reset to defaults** puts everything back.

## The settings file

**Open file** shows the file behind the window, `~/.config/md-editor/settings.toml`. You can edit it by hand; md-editor picks up the changes when you go back to its window. A line it can't read is skipped, and the status bar says which one.
