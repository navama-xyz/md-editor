# md-editor

A lightweight, minimal Markdown editor for Linux, written in Rust with
[egui](https://github.com/emilk/egui).

![md-editor: outline, editor and live preview](docs/screenshot.png)

## Features

- **Split view**: the Markdown source on the left, a live preview on the right,
  scrolled in sync.
- **GitHub Flavored Markdown**: tables, task lists, strikethrough, footnotes and
  bare-URL links. Local and remote images, with remote images downloaded in the
  background and cached on disk.
- **Folders**: a file tree of the opened folder, recent files, and the last
  session (folder, file, cursor, window size) restored on start.
- **Outline**: the document's headings as a collapsible table of contents; the
  section in view is highlighted.
- **Writing**: autosave, find and replace (with regular expressions), word wrap,
  formatting toolbar and shortcuts, lists that continue on Enter, and pasted
  images saved into `assets/` next to the file.
- **Spell check** with Hunspell dictionaries (system ones, plus a bundled
  English (US)).
- **DOCX export** on A4 or US Letter pages, through the
  [`md2docx`](https://github.com/zukigit/shared-libs-rust/tree/main/md2docx)
  library.
- **Settings**: editor font and size, preview text size, word wrap and spell
  check, saved to a TOML file you can also edit by hand.
- Dark theme with a yellow accent. Chinese, Japanese and Korean text is shown
  with a system CJK font.
- Small and quick: about 55 MB of memory when idle and a first frame in about
  0.1–0.15 s on a typical laptop.

## Building

md-editor runs on Linux (Wayland or X11) and needs Rust 1.95 or newer (egui
0.38's minimum).

On Fedora:

```sh
sudo dnf install rust cargo openssl-devel pkgconf-pkg-config fontconfig
git clone https://github.com/zukigit/md-editor.git
cd md-editor
cargo run --release
```

The `md2docx` dependency is fetched from GitHub over SSH, so a GitHub SSH key is
needed for the first build.

Optional: install more Hunspell dictionaries (for example `hunspell-en-GB` or
`hunspell-de`) to spell check other languages; they appear in Settings.

## Keyboard shortcuts

| Action | Shortcut |
|---|---|
| Open folder / open file | Ctrl+O / Ctrl+Shift+O |
| Save (files are also saved automatically) | Ctrl+S |
| Find / find and replace | Ctrl+F / Ctrl+H |
| Next / previous match | Enter or F3 / Shift+Enter or Shift+F3 |
| Undo / redo | Ctrl+Z / Ctrl+Shift+Z or Ctrl+Y |
| Bold / italic / strikethrough | Ctrl+B / Ctrl+I / Ctrl+Shift+X |
| Inline code or code block / link | Ctrl+E / Ctrl+K |
| Heading 1–6 / remove heading | Ctrl+1 … Ctrl+6 / Ctrl+0 |
| Numbered / bullet list | Ctrl+Shift+7 / Ctrl+Shift+8 |
| Task list, unchecked / checked | Ctrl+Shift+9 / Ctrl+Shift+0 |
| Indent / outdent a list item | Tab / Shift+Tab |
| Paste an image from the clipboard | Ctrl+V |
| Toggle word wrap | Alt+Z |
| Export to DOCX (last page size) | Ctrl+Shift+E |
| Settings | Ctrl+, |
| Close a menu, the find bar or a window | Escape |

The ☰ menu at the top left has open, recent files, find, export and settings.
Right-click a misspelled word for suggestions.

## Files

| What | Where |
|---|---|
| Settings | `~/.config/md-editor/settings.toml` |
| Your spelling word list | `~/.config/md-editor/dictionary.txt` |
| Session and recent files | `~/.local/state/md-editor/` |
| Downloaded images | `~/.cache/md-editor/images/` |

The usual `XDG_CONFIG_HOME`, `XDG_STATE_HOME` and `XDG_CACHE_HOME` variables are
respected.

md-editor draws with wgpu on its OpenGL backend. To try another backend, set
`WGPU_BACKEND`, for example `WGPU_BACKEND=vulkan md-editor`.

## Development

```sh
cargo test
cargo clippy --all-targets
```

The requirements document is in [`docs/`](docs/) and the designs, made in
FigCraft, are in [`design/`](design/).

## License

MIT; see [LICENSE](LICENSE).

Bundled third-party files keep their own licenses: the Inter font
([`assets/fonts/Inter-LICENSE.txt`](assets/fonts/Inter-LICENSE.txt)), the Hack
font ([`assets/fonts/Hack-LICENSE.md`](assets/fonts/Hack-LICENSE.md)) and the
English (US) Hunspell dictionary from SCOWL
([`assets/dictionaries/LICENSE-en_US.txt`](assets/dictionaries/LICENSE-en_US.txt)).
