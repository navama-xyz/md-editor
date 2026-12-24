<p align="center">
  <img src="design/icon/readme-md-editor-icon.png" height="128" alt="md-editor icon">
  <img src="design/icon/divider.svg" height="128" alt="">
  <a href="https://navama.xyz"><img src="design/icon/readme-navama-logo.png" height="128" alt="NAVAMA.xyz"></a>
</p>

<h1 align="center">md-editor</h1>

<p align="center">A lightweight Markdown editor for Linux, written in Rust.</p>

![Editor and live preview, scrolled in sync](docs/screenshot.png)

## Install

On RHEL 9+, AlmaLinux, Rocky Linux, CentOS Stream 9+ or Fedora:

```sh
sudo dnf install ./md-editor-0.1.0-linux-x86_64.rpm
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
Markdown, and a layout you can change: drag the sidebar's edge or the divider
between the editor and the preview to resize them or to close one, or pick
Split, Editor or Preview at the right of the path bar.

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
