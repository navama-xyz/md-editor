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

**Find and replace**, with regular expressions.

![Find and replace](docs/images/find-replace.png)

**Open folders, recent files, export to DOCX** from the ☰ menu.

![The ☰ menu](docs/images/menu.png)

**Settings**: fonts, word wrap, spell check.

![Settings](docs/images/settings.png)

Also: outline, spell check, autosave, images in the preview, GitHub Flavored
Markdown, and a layout you can change: drag the sidebar's edge to resize or
hide it, and pick Split, Editor or Preview at the right of the path bar.

## Plugins and AI agents

☰ menu → **Plugins…** installs plugins: a plugin is a single `.so` file, and
md-editor shows what it is before installing it.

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
