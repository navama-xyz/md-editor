<p align="center">
  <img src="design/icon/md-editor-256.png" width="112" alt="md-editor icon">
</p>

<h1 align="center">md-editor</h1>

<p align="center">A lightweight Markdown editor for Linux, written in Rust by</p>

<p align="center">
  <img src="design/icon/navama-xyz-lockup-readme.svg" width="260" alt="NAVAMA.xyz">
</p>

![md-editor in action: live preview, synced scrolling, find and replace, layouts and DOCX export](docs/images/promo-short.gif)

## Install

On RHEL 9+, AlmaLinux, Rocky Linux, CentOS Stream 9+ or Fedora:

```sh
sudo dnf install ./md-editor-0.1.3-linux-x86_64.rpm
```

<details>
<summary>Files it installs</summary>

| File | What |
|---|---|
| `/usr/bin/md-editor` | The app |
| `/usr/share/applications/md-editor.desktop` | Applications menu entry |
| `/usr/share/icons/hicolor/{16x16,24x24,32x32,48x48,64x64}/apps/md-editor.png` | Small icons |
| `/usr/share/icons/hicolor/{128x128,256x256,512x512}/apps/md-editor.png` | Large icons |
| `/usr/share/icons/hicolor/scalable/apps/md-editor.svg` | Scalable icon |
| `/usr/share/licenses/md-editor/` | Licenses: `LICENSE`, `Inter-LICENSE.txt`, `Hack-LICENSE.md`, `LICENSE-en_US.txt` |
| `/usr/share/doc/md-editor/README.md` | This README |

The app also keeps your own files, which `sudo dnf remove md-editor` leaves:

| File | What |
|---|---|
| `~/.config/md-editor/settings.toml` | Settings |
| `~/.config/md-editor/dictionary.txt` | Words added to the spell checker |
| `~/.local/state/md-editor/` | Last session and recent files |
| `~/.cache/md-editor/images/` | Downloaded preview images |

</details>

## Features

**Live preview**: the page updates while you type.

![Live preview](docs/images/md-editor-usage-gifs/02-live-preview.gif)

**Folders**: browse and open your notes in the sidebar.

![Files and folders](docs/images/md-editor-usage-gifs/01-files-and-folders.gif)

**Find and replace**, with regular expressions.

![Replace with a regular expression](docs/images/md-editor-usage-gifs/11-replace-with-regex.gif)

**Export to DOCX** from the ☰ menu, in A4 or US Letter.

![Export to DOCX](docs/images/md-editor-usage-gifs/15-export-docx.gif)

**Settings**: fonts, word wrap, spell check.

![Settings](docs/images/md-editor-usage-gifs/13-settings.gif)

More, step by step:

<details>
<summary>Writing: formatting, lists, images, spell check</summary>

**GitHub Flavored Markdown**: tables, task lists, strikethrough, code and footnotes.

![GitHub Flavored Markdown](docs/images/md-editor-usage-gifs/26-github-flavored-markdown.gif)

**Format** the selected text with the toolbar or a shortcut.

![Formatting](docs/images/md-editor-usage-gifs/03-formatting.gif)

**Lists** continue when you press Enter; Tab and Shift+Tab change the level.

![Lists](docs/images/md-editor-usage-gifs/04-lists.gif)

**Paste an image** with Ctrl+V: it is saved in the `assets` folder next to your file.

![Pasting an image](docs/images/md-editor-usage-gifs/06-images.gif)

**Images from the web** show in the preview too.

![Images from the web](docs/images/md-editor-usage-gifs/27-web-images.gif)

**Spell check**: right-click an underlined word for suggestions, or add it to your dictionary.

![Spell check](docs/images/md-editor-usage-gifs/12-spell-check.gif)

**Spell check language**: change it, or turn spell check off, in Settings.

![Spell check settings](docs/images/md-editor-usage-gifs/28-spell-check-options.gif)

</details>

<details>
<summary>Files: open, save, pick up where you left off</summary>

**Open a folder or a file** from the ☰ menu.

![Opening a folder and a file](docs/images/md-editor-usage-gifs/29-open-folder-and-file.gif)

**Save** with Ctrl+S.

![Saving](docs/images/md-editor-usage-gifs/20-save.gif)

**Autosave**, and automatic reload when another program changes the file.

![Autosave and reload](docs/images/md-editor-usage-gifs/14-autosave-and-reload.gif)

**Your last session** comes back when you open md-editor again.

![Session restore](docs/images/md-editor-usage-gifs/17-session-restore.gif)

</details>

<details>
<summary>Getting around: outline, links, find, layout</summary>

**Outline**: click a heading to jump to it.

![Outline](docs/images/md-editor-usage-gifs/07-outline.gif)

**Synced scrolling**: the editor and the preview move together.

![Synced scrolling](docs/images/md-editor-usage-gifs/08-scroll-sync.gif)

**Links and footnotes** work in the preview, also links to your other notes.

![Links and footnotes](docs/images/md-editor-usage-gifs/05-links-and-footnotes.gif)

**Find** with Ctrl+F; Enter goes to the next match.

![Find](docs/images/md-editor-usage-gifs/10-find.gif)

**Layout**: pick Split, Editor or Preview, and drag the sidebar's edge to resize or hide it.

![Views and sidebar](docs/images/md-editor-usage-gifs/09-views-and-sidebar.gif)

</details>

## Plugins and AI agents

☰ menu → **Plugins…** installs plugins: a plugin is a single `.so` file, and
md-editor shows what it is before installing it.

![Installing and removing a plugin](docs/images/md-editor-usage-gifs/16-plugins.gif)

The **MCP server plugin** lets AI agents drive md-editor through the
[Model Context Protocol](https://modelcontextprotocol.io): read what's open,
run commands, click, drag and type, take screenshots and record short MP4
videos (with `ffmpeg` installed). Download
`md-editor-mcp-plugin-<version>-linux-x86_64.so` from
[md-editor-mcp-plugin](https://github.com/navama-xyz/md-editor-mcp-plugin/releases),
install it from the Plugins window, then add md-editor to your agent's MCP
servers:

```json
{ "mcpServers": { "md-editor": { "command": "md-editor", "args": ["--mcp"] } } }
```

The agent starts md-editor itself; it closes when the agent is done. While an
agent is connected, the status bar shows an **MCP** badge.

![An AI agent writing a note over MCP](docs/images/md-editor-usage-gifs/18-mcp-agent.gif)

<details>
<summary>More of what an agent can do</summary>

Type, drag, scroll and take screenshots.

![MCP tools in use](docs/images/md-editor-usage-gifs/30-mcp-tools.gif)

</details>

md-editor answers the agent only while its window can draw, so a locked
screen pauses it. To let an agent work unattended, give md-editor a virtual
display of its own, for example with KDE's compositor:

```sh
XDG_CONFIG_HOME=$(mktemp -d) dbus-run-session -- \
    kwin_wayland --virtual --no-lockscreen --socket md-editor-agent &
```

(`dbus-run-session` matters on a KDE desktop: without it, stopping this KWin
can switch off your desktop's own shortcuts, such as Alt+Tab)

and point the agent's md-editor at it:

```json
{ "mcpServers": { "md-editor": {
    "command": "md-editor", "args": ["--mcp"],
    "env": { "WAYLAND_DISPLAY": "md-editor-agent", "WGPU_BACKEND": "vulkan" } } } }
```

## Testing with an AI agent

[`tests/ai/`](tests/ai/) holds md-editor's reusable test cases for an AI
agent: plain Markdown files, one per test, with setup, steps and the
expected result. `scripts/ai-test-env.sh up` prepares a throwaway
environment (sample notes, the MCP plugin, a virtual display) and prints the
MCP server to give the agent; [`tests/ai/RUNNER.md`](tests/ai/RUNNER.md) is
what the agent follows and how it reports.

`scripts/ai-soak-test.py` (test T31) uses every function for 6 hours and
checks that md-editor's memory doesn't keep growing.

## Build

The `.rpm`, with Podman or Docker only (it uses ready-made build containers):

```sh
scripts/build-rpm.sh v0.2.0   # → dist/md-editor-0.2.0-linux-x86_64.rpm
```

From source (Rust 1.95+):

```sh
MD_EDITOR_VERSION=v0.2.0 cargo build --release
```

The version tag is optional; without it the version comes from `Cargo.toml`.

<details>
<summary>Keyboard shortcuts</summary>

| Action | Shortcut |
|---|---|
| Open folder / file | Ctrl+O / Ctrl+Shift+O |
| Save | Ctrl+S |
| Find / replace | Ctrl+F / Ctrl+H |
| Bold / italic / strikethrough | Ctrl+B / Ctrl+I / Ctrl+Shift+X |
| Code / link | Ctrl+E / Ctrl+K |
| Heading 1–6 / none | Ctrl+1 … Ctrl+6 / Ctrl+0 |
| Numbered / bullet / task list | Ctrl+Shift+7 / 8 / 9 |
| Show / hide the sidebar | Ctrl+\\ |
| Split / editor only / preview only | Ctrl+Alt+1 / 2 / 3 |
| Word wrap | Alt+Z |
| Export to DOCX | Ctrl+Shift+E |
| Settings | Ctrl+, |

</details>

## License

MIT. Bundled fonts and dictionary keep their own licenses (see `assets/`).
