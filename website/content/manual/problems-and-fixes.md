+++
title = "Problems and fixes"
description = "What to do when something does not work."
weight = 160
[extra]
group = "Look up"
+++

## A file doesn't show in the sidebar

Only files ending in `.md` or `.markdown` show, and hidden files and folders don't. Rename the file, or open the folder it is in with <kbd>Ctrl+O</kbd>.

## A picture doesn't show in the preview

- For a file, check the path: it starts at the folder of your Markdown file.
- For a web picture, check that the address starts with `http://` or `https://` and opens in your browser.

## Open and save windows don't appear

They come from your desktop, through a service called a portal. Check that `xdg-desktop-portal` and the one for your desktop, such as `xdg-desktop-portal-gnome` or `xdg-desktop-portal-kde`, are installed. Then log out and back in.

## My settings are gone

If `settings.toml` has a mistake in it, md-editor uses the defaults and says so in the status bar. Fix the file, or click **Reset to defaults** in Settings.

## “The MCP plugin is not installed”

`md-editor --mcp` needs the [MCP server plugin](@/manual/ai-agents.md). [Download it](@/plugins.md), then install it from **☰ menu → Plugins…**.

## An agent stopped answering

Your screen is probably locked. See [Let it work while you are away](@/manual/ai-agents.md#let-it-work-while-you-are-away).

## Something else

[Report a problem](https://github.com/navama-xyz/md-editor/issues) on GitHub. Say which version you have (`md-editor --version`), which Linux, and what you did.
