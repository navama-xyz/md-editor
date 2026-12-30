# Changelog

All notable changes to md-editor are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## [0.1.6] - 2026-12-30

Big notes take far less memory, and links follow a renamed note or folder. Works
with the MCP plugin 0.1.1
([md-editor-mcp-plugin](https://github.com/navama-xyz/md-editor-mcp-plugin/releases/tag/v0.1.1)).

### Added

- After you rename a note or folder, md-editor finds the links to it in the other
  notes and asks before it updates them. AI test case T35 covers
  it, and the six-hour memory test (T31) renames linked folders and edits a 1 MB
  note too.

### Fixed

- The editor and the preview stay at the same place in a big note. Before, they
  drifted apart the further you scrolled.
- A link with a "%" right before some letters, such as `[x](%aé)`, no longer
  crashes md-editor when it is clicked.
- Clicking a folder in the file list marks it, and takes the mark off the note
  that was clicked before. AI test case T34 covers it.
- A big note's memory is given back when you open another one. Before, a 1 MB
  note could keep about 390 MB until the app was closed. A note you leave keeps
  at most 4 MB of undo steps, so a big one keeps only its newest steps.
- An open big note takes far less memory: a 1 MB note about 80 MB instead of
  310 MB, a 5 MB note about 240 MB instead of 1.4 GB. Its undo steps take at most
  50 MB, so a 1 MB note keeps about 50 of them and a 5 MB note about 10. Clicking
  around in a big note no longer uses them up. AI test case T36 covers it.
- Big notes are drawn about twice as fast: line numbers and spelling underlines
  that are off screen are no longer drawn.

## [0.1.5] - 2026-12-29

New files from inside the app, a right-click menu in the file list, a package for
Debian and Ubuntu, and a website: <https://mde.navama.xyz>. Version 0.1.4 was
never released; its changes are included here. Works with the MCP plugin 0.1.1
([md-editor-mcp-plugin](https://github.com/navama-xyz/md-editor-mcp-plugin/releases/tag/v0.1.1)).

### Added

- New file: press Ctrl+N or choose **New File…** in the ☰ menu, and type a name in
  the file list. An existing file is never overwritten. AI test case T32 covers
  it, and the six-hour memory test (T31) makes new files too.
- A right-click menu in the file list: **New File**, **New Folder**, **Rename**,
  **Trash** and **Delete**. An open note keeps its unsaved changes and undo steps
  when it or its folder is renamed. Delete asks first, and Trash doesn't, because
  you can get the file back from the system's trash. AI test case T33 covers it.
- A `.deb` package for Debian 12, Ubuntu 22.04, Linux Mint 21 and later.
  `scripts/build-deb.sh` builds it, and `scripts/build-packages.sh all` builds
  both packages from the same binary.
- A website with the manual, the plugins and a promo video. Its source is in
  `website/`.

### Changed

- The README is now a banner that links to the website, where the install steps
  and the manual are.
- The top bar says only "md-editor", without ".navama.xyz".

## [0.1.3] - 2026-12-29

Mostly fixes. Works with the MCP plugin 0.1.1
([md-editor-mcp-plugin](https://github.com/navama-xyz/md-editor-mcp-plugin/releases/tag/v0.1.1)).

### Added

- `md-editor --version` (or `-V`) prints the version.
- Seven more AI test cases (T25 to T31). T31 uses every function for six hours
  to find memory leaks (`scripts/ai-soak-test.py`).

### Changed

- `scripts/ai-test-env.sh` installs the MCP plugin 0.1.1 by default.

### Fixed

- The toolbar's formatting buttons keep the selection and the keyboard focus in
  the editor, so you can type or press Ctrl+Z right after a click.
- Clicking the empty space below the text puts the caret at the end of the
  text; before, the click did nothing.
- The sidebar's edge stays under the pointer while it is dragged; it lagged
  behind by 7 points or more, so the sidebar got the wrong width.
- A long path in the footer of the Settings window no longer runs over the
  buttons. There and in the Plugins window it ends in "…", and the full path
  shows on hover.
- Pictures shown in the preview are released from memory when another file is
  opened; before, each one stayed in memory until md-editor was closed.
- With the find bar open, a change that cut off a match at the end of the text
  (Backspace, undo, redo) froze the app and used up all memory.
- Ctrl+Z right after a click on Replace or Replace all undoes it; before, it did
  nothing. Undo also no longer counts moving the caret as a step, so one Ctrl+Z
  is enough after a click in the text.
- Replace goes to the next match when none is current, as after undoing Replace
  all; before, it did nothing.
- "Exported to …", "Replaced … matches" and "Saved pasted image as …" leave the
  status bar after 10 seconds, and the save state shows again. Errors stay.
- An AI agent's click or key press is answered after md-editor has handled it;
  before, an agent that read the text right away could get the old text.
- `scripts/ai-test-env.sh`: the virtual display starts with the default
  settings, and the script stops with an error if it doesn't start. It runs in
  a D-Bus session of its own, so stopping it no longer switches off the
  desktop's shortcuts (Alt+Tab) on KDE.

## [0.1.2] - 2026-12-28

Phases 19 to 21, from the requirements document
`docs/RD_v0.12_2026-12-24.docx`. Works with the MCP plugin 0.1.0
([md-editor-mcp-plugin](https://github.com/navama-xyz/md-editor-mcp-plugin/releases/tag/v0.1.0)).

### Added

- Plugins (phase 20a): ☰ menu → Plugins… lists the installed plugins, with
  Remove, Open folder and Install from file…. A plugin is a single `.so` file;
  before installing, md-editor shows its name, version, author and description,
  read from the file without running it, with a warning to install only
  plugins you trust. Plugins are kept in `~/.local/share/md-editor/plugins`.
  A file that is not a usable plugin is refused with the reason.
- `md-editor --mcp` starts the installed MCP plugin (published separately, from
  github.com/navama-xyz/md-editor-mcp-plugin). Without it, md-editor says so
  on standard error and exits with an error. While an AI agent is connected, an
  MCP badge shows in the status bar.
- Automation hooks for plugins: read the app's state, run its commands,
  simulate mouse and keyboard input, take screenshots and read where the main
  parts of the window are.
- Recording for the MCP plugin (phase 20b): md-editor writes its window's
  frames into the plugin's ffmpeg at a steady 30 frames a second, with the
  agent's pointer drawn as a white arrow and a yellow ring where it clicks;
  the MCP badge is hidden in the video.
- With `--mcp`, md-editor saves and closes when the agent disconnects.
- Reusable AI test cases (phase 21): 24 tests in `tests/ai/cases/` covering
  files, editing, preview, layout, find, settings, export, plugins and MCP,
  with sample notes, a guide for the agent (`tests/ai/RUNNER.md`) and
  `scripts/ai-test-env.sh`, which prepares an isolated environment with the
  published MCP plugin and a virtual display.
- `plugins.install_from` command for plugins: Install from file… with a given
  file, so an agent can test installing without the system's file dialog.

### Changed

- The shared libraries come from shared-libs-rust by their own version tags,
  at exact versions set in `Cargo.toml`: md2docx 0.1.0 (`md2docx-v0.1.0`) and
  egui-plugin 0.1.0 (`egui-plugin-v0.1.0`).
- The divider between the editor and the preview no longer drags: it is a
  fixed separator and Split is always 50 / 50. The editor and the preview are
  closed and reopened only with the Split | Editor | Preview switch or
  Ctrl+Alt+1 / 2 / 3, and a closed pane leaves no grip behind.
- The sidebar is 240–480 px wide, so its edge always lines up with the divider
  in the top bar. While you drag its edge it follows the pointer all the way
  to the window edge; let go left of 240 px and it slides closed.
- The sidebar slides open and closed in a quarter of a second, instead of
  appearing or disappearing at once: after a drag, with Ctrl+\\, and when the
  edge line is clicked.
- While the sidebar is hidden, the whole left window edge opens it: a thin
  line from top to bottom instead of a grip. Hovering anywhere on it lights up
  the whole line; click it to open the sidebar at its last width, or drag it
  to open it to where you let go. Like the grip, the line dims to 5 % after
  3 seconds.
- The split ratio is no longer saved with the session, and a saved sidebar
  width under 240 px opens as 240 px.

## [0.1.1] - 2026-12-24

Phase 18, from the requirements document `docs/RD_v0.4_2026-12-24.docx`.

### Added

- A Split | Editor | Preview switch at the right of the path bar, and
  Ctrl+Alt+1 / 2 / 3, to show both panes, only the editor or only the preview.
- The divider between the editor and the preview can be dragged; each side
  keeps at least 240 px. Dragging it further closes that side, and the grip it
  leaves at the window edge opens it again (click: as before; drag: to where
  you let go). Double-click the divider for 50 / 50.
- The sidebar can be resized by dragging its edge (180–480 px). Dragging it
  below 120 px hides it; a grip at the left edge brings it back, and Ctrl+\\
  hides or shows it.
- The grips of closed panes dim to 5 % after 3 seconds and light up on hover.
- In Preview-only view, clicking a heading in the Outline scrolls the preview
  to it.
- The sidebar width, whether it is shown, the split ratio and the view are
  restored with the session.

### Changed

- The app icon no longer has the NAVAMA.xyz band, at any size or place
  (window, top bar, About window, installed icons, README).
- The search icon is gone from the top bar; Find and Replace are in the ☰ menu
  and on Ctrl+F / Ctrl+H. Find opens the editor again if it was closed.
- The repository and `shared-libs-rust` moved to github.com/navama-xyz.

## [0.1.0] - 2026-12-23

The first version, built phase by phase from the requirements document
(`docs/RD_v0.3_2026-12-23.docx`).

### Added

- Main window: top bar with the ☰ menu, a formatting toolbar and search; a
  sidebar with Files and Outline tabs; a status bar with save state, cursor
  position, word count, encoding and line endings.
- Editor and live preview side by side, scrolled in sync, with line numbers,
  current-line highlight and light Markdown colouring.
- GitHub Flavored Markdown preview: headings, lists, task lists, tables,
  quotes, code blocks, footnotes, links (web, other Markdown files and
  headings) and bare-URL links.
- Images in the preview from local files and from http/https URLs; remote
  images load in the background and are cached in `~/.cache/md-editor/images`.
- Folders: open a folder or a single file, a file tree of the folder, and a
  path bar above the editor whose folders show themselves in the file tree.
- Files are saved atomically, keep their line endings and BOM, and are
  reloaded when changed outside the app, with a choice when there are unsaved
  edits.
- Autosave, session restore (folder, expanded folders, file, cursor, scroll,
  window size) and a recent files list.
- Outline of the document's headings, collapsible, with the section in view
  highlighted.
- Find and replace with match case, whole word and regular expressions; Replace
  and Replace all are single undo steps.
- Formatting toolbar and shortcuts for headings, bold, italic, strikethrough,
  lists, task lists, code, links and images; lists continue on Enter and indent
  with Tab.
- Pasting an image saves it as a PNG in `assets/` next to the file and links it.
- Settings window and `~/.config/md-editor/settings.toml`: editor font and
  size, word wrap, preview text size, spell check and its language.
- A system CJK font as a fallback, so Chinese, Japanese and Korean text shows.
- DOCX export on A4 or US Letter pages, with Word heading styles, real lists,
  hyperlinks, footnotes, tables and embedded images (the `md2docx` library from
  `shared-libs-rust`).
- Spell check with Hunspell dictionaries from the system plus a bundled
  English (US) one: misspelled words are underlined, with suggestions, Add to
  dictionary and Ignore on right-click.
- The app icon, with the NAVAMA.xyz band, also used as the logo in the app;
  the top bar reads md-editor.navama.xyz.
- An `.rpm` installer for RHEL 9 and later, AlmaLinux, Rocky Linux, CentOS
  Stream and Fedora, with an applications menu entry and icons. It is built
  in two containers (Podman or Docker) with `scripts/build-rpm.sh`.

- An About window (☰ menu → About md-editor, or the version at the right end
  of the status bar) with the version, NAVAMA.xyz and links.
- The version can be set when compiling: `MD_EDITOR_VERSION=v0.2.0 cargo build`
  or `scripts/build-rpm.sh v0.2.0`; otherwise it is the one in `Cargo.toml`.

- CI on GitHub Actions runs the tests and a release build on every push to main.
  Pushing a version tag (`v0.1.0`) builds the `.rpm` and drafts a GitHub
  Release with it and its SHA-256 checksum.

### Changed

- Remote images are downloaded with rustls instead of the system's OpenSSL,
  so one binary runs on systems with different OpenSSL versions.

### Performance

- wgpu uses only its OpenGL backend: idle memory about 56 MB instead of about
  95 MB, and the first frame in about 0.1–0.15 s instead of about 0.23 s.
- Release builds are stripped (about 24 MB).
