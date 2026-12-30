#!/usr/bin/env python3
"""Runs md-editor hard for hours and watches its memory (tests/ai/cases/T31).

It drives `md-editor --mcp` the way an AI agent does and uses every function,
round after round. After each round md-editor is back in the same state
(README.md open, everything else closed), and its memory is measured there: in
a healthy app that number levels off, with a leak it keeps rising.

    cargo build --release
    scripts/ai-test-env.sh up
    scripts/ai-soak-test.py                 # 6 hours
    scripts/ai-soak-test.py --hours 0.1     # a try-out, too short for a verdict
    scripts/ai-soak-test.py --only find,export   # to narrow a leak down

Writes <report>.md, <report>.csv (one line a round) and screenshots to
tests/ai/reports/. Exit code: 0 pass, 1 fail, 2 no verdict.
Needs only Python 3, and ffmpeg for the recording step.
"""

import argparse
import base64
import csv
import http.server
import json
import os
import pathlib
import queue
import re
import shutil
import signal
import statistics
import struct
import subprocess
import sys
import threading
import time
import zlib

REPO = pathlib.Path(__file__).resolve().parent.parent
MB = 1024 * 1024
SOCKET = "md-editor-ai-test"  # as in ai-test-env.sh
ANSWER_TIME = 90  # seconds; longer means md-editor hangs
MIN_HOURS = 1  # shorter runs get no verdict: the warm-up looks like a leak
MAX_THREADS_GROWTH = 5
MAX_FILES_GROWTH = 10


class Stopped(Exception):
    """md-editor crashed, hung or used too much memory."""


# --- Measuring ---------------------------------------------------------------


def memory(pid):
    """Bytes of the process's own memory: heap and stacks, also when swapped out.

    Not RSS: that also counts files mapped from disk (fonts, libraries).
    """
    fields = dict(re.findall(r"^(\w+):\s+(\d+) kB", pathlib.Path(f"/proc/{pid}/smaps_rollup").read_text(), re.M))
    return (int(fields["Anonymous"]) + int(fields["Swap"])) * 1024


def display_memory(pid):
    """The same for the virtual display: KWin doesn't let others read smaps."""
    fields = dict(re.findall(r"^(\w+):\s+(\d+) kB", pathlib.Path(f"/proc/{pid}/status").read_text(), re.M))
    return (int(fields["RssAnon"]) + int(fields["VmSwap"])) * 1024


def gpu_memory(pid):
    """Bytes of graphics memory, where the driver tells (0 where it doesn't)."""
    clients = {}
    for info in pathlib.Path(f"/proc/{pid}/fdinfo").iterdir():
        try:
            text = info.read_text()
        except OSError:
            continue  # closed meanwhile
        client = re.search(r"^drm-client-id:\s*(\d+)", text, re.M)
        if client:
            sizes = re.findall(r"^drm-total-\w+:\s*(\d+) ?(\w*)", text, re.M)
            unit = {"": 1, "KiB": 1024, "MiB": MB}
            clients[client[1]] = sum(int(n) * unit.get(u, 1) for n, u in sizes)
    return sum(clients.values())


def measure(pid):
    return {
        "memory": memory(pid),
        "gpu": gpu_memory(pid),
        "threads": len(os.listdir(f"/proc/{pid}/task")),
        "files": len(os.listdir(f"/proc/{pid}/fd")),
    }


# --- md-editor over MCP ------------------------------------------------------


class Editor:
    def __init__(self, exe, env_dir, log, limit):
        env = dict(os.environ)
        for name in ("config", "state", "data", "cache"):
            env[f"XDG_{name.upper()}_HOME"] = str(env_dir / name)
        if (env_dir / "kwin.pid").exists():
            env.update(WAYLAND_DISPLAY=SOCKET, WGPU_BACKEND="vulkan")
        command = [str(exe), "--mcp"]
        # Two nets, so a leak can't take the desktop down: this watches the
        # memory each second, and the kernel stops md-editor (only) at 1.5 times.
        cap = ["systemd-run", "--user", "--scope", "--quiet", "--collect",
               "-p", f"MemoryMax={limit * 3 // 2}", "-p", "MemorySwapMax=0"]
        if shutil.which("systemd-run") and subprocess.run([*cap, "true"], capture_output=True).returncode == 0:
            command = cap + command  # a scope keeps the process id
        self.process = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=log, env=env)
        self.pid = self.process.pid
        self.id = 0
        self.errors = []
        self.stopped = None
        self.peak = 0
        self.lines = queue.Queue()
        threading.Thread(target=self._read, daemon=True).start()
        threading.Thread(target=self._watch, args=(limit,), daemon=True).start()
        self.request("initialize", {"protocolVersion": "2025-06-18"})

    def _read(self):
        for line in self.process.stdout:
            self.lines.put(line)
        self.lines.put(None)

    def _watch(self, limit):
        while self.process.poll() is None:
            try:
                now = memory(self.pid)
            except (OSError, KeyError):
                return
            self.peak = max(self.peak, now)
            if now > limit:
                self.stopped = f"md-editor used {now // MB} MB, over the limit of {limit // MB} MB"
                self.process.kill()
                return
            time.sleep(1)

    def request(self, method, params):
        self.id += 1
        message = {"jsonrpc": "2.0", "id": self.id, "method": method, "params": params}
        what = params.get("arguments", {}).get("id") or params.get("name") or method
        try:
            self.process.stdin.write(json.dumps(message).encode() + b"\n")
            self.process.stdin.flush()
            line = self.lines.get(timeout=ANSWER_TIME)
        except (OSError, queue.Empty) as e:
            line = None
            if isinstance(e, queue.Empty):
                self.stopped = f"md-editor didn't answer for {ANSWER_TIME} s"
                self.process.kill()
        if line is None:
            code = self.process.wait(10)
            raise Stopped(f"{self.stopped or f'md-editor ended by itself (exit code {code})'}, during {what}")
        return json.loads(line)["result"]

    def tool(self, name, **arguments):
        result = self.request("tools/call", {"name": name, "arguments": arguments})
        if result.get("isError"):
            self.error(f"{name} {arguments}: {result['content'][0]['text']}")
        return result["content"]

    def error(self, text):
        self.errors.append(text)
        print(f"  problem: {text[:300]}", flush=True)

    def expect(self, ok, what):
        if not ok:
            self.error(f"unexpected: {what}")

    def ask(self, name):
        return json.loads(self.tool(name)[0]["text"])

    def state(self):
        return self.ask("get_state")

    def text(self):
        return self.state()["text"]

    def run(self, command, **params):
        return self.tool("run_command", id=command, params=params)

    def open(self, path):
        self.run("file.open", path=str(path))

    def key(self, key, **modifiers):
        self.tool("press_key", key=key, modifiers=modifiers)

    def type(self, text):
        self.tool("type_text", text=text)

    def click(self, x, y):
        self.tool("click", x=x, y=y)

    def wait(self, ms):
        self.tool("wait", ms=ms)

    def screenshot(self, path):
        for part in self.tool("screenshot"):
            if part["type"] == "image":
                path.write_bytes(base64.b64decode(part["data"]))

    def close(self):
        """Ends the session as an agent does; md-editor saves and closes."""
        self.process.stdin.close()
        try:
            return self.process.wait(30)
        except subprocess.TimeoutExpired:
            self.process.kill()
            return "none: it didn't close within 30 s"


# --- The notes it works on ---------------------------------------------------


def png(seed, width=640, height=400):
    """A colourful picture, different for each seed."""
    rows = b"".join(
        b"\0" + bytes(v for x in range(width) for v in ((x + seed * 37) & 255, (y * 2 + seed * 11) & 255, (x ^ y) & 255))
        for y in range(height)
    )

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    header = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(rows, 1)) + chunk(b"IEND", b"")


class Pictures(http.server.BaseHTTPRequestHandler):
    """Serves pictures on this computer, for web images without the internet."""

    def do_GET(self):
        body = png(zlib.crc32(self.path.encode()) & 0xFFFF)
        self.send_response(200)
        self.send_header("Content-Type", "image/png")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_):
        pass


class Notes:
    def __init__(self, env_dir, web):
        self.dir = env_dir / "soak"
        self.out = env_dir / "out"
        self.web = web
        shutil.rmtree(self.dir, ignore_errors=True)
        shutil.copytree(env_dir / "notes", self.dir)
        self.out.mkdir(exist_ok=True)
        (self.dir / "assets").mkdir()
        for i in range(4):
            (self.dir / f"assets/picture-{i}.png").write_bytes(png(i))
        big = ["# A big note\n"]
        for s in range(1, 301):
            big.append(f"\n## Part {s}\n\nSome **bold**, *italic* and `code` text with a [link](README.md), item {s}.\n")
            big.append("".join(f"- point {p} of part {s}, with a mispeled word\n" for p in range(1, 6)))
            big.append(f"\n| Name | Value |\n|---|---:|\n| part | {s} |\n\n```rust\nfn part_{s}() {{}}\n```\n")
        pictures = "".join(f"\n![local {i}](assets/picture-{i}.png)\n" for i in range(4))
        pictures += "".join(f"\n![web {i}]({web}/fixed-{i}.png)\n" for i in range(4))
        extra = {
            "big.md": "".join(big),
            "pictures.md": "# Pictures\n" + pictures,
            "edit/find.md": "# Find\n\n" + "".join(f"The cat {i} saw Item {i}.\n" for i in range(1, 201)),
        }
        for name, text in extra.items():
            (self.dir / name).write_text(text)
        self.texts = {p: p.read_text() for p in self.dir.rglob("*.md")}

    def __truediv__(self, name):
        return self.dir / name

    def restore(self):
        for path, text in self.texts.items():
            if path.read_text() != text:
                path.write_text(text)


# --- What a round does: every function, in groups ----------------------------


def files(e, notes, n):
    """Folders, the sidebar's tree, and files that come and go on disk."""
    e.run("folder.open", path=str(notes / "docs"))
    e.run("folder.open", path=str(notes.dir))
    for _ in range(3):
        for path in notes.texts:
            e.open(path)
    for _ in range(4):
        e.click(70, 127)  # expands or collapses a folder
    for i in range(20):
        (notes / f"extra-{i}.md").write_text(f"# Extra {i}\n")
    e.wait(500)
    for i in range(20):
        (notes / f"extra-{i}.md").unlink()
    e.wait(500)


def typing(e, notes, n):
    """Typing, lists that continue, autosave, undo and redo."""
    path = notes / "edit/typing.md"
    e.open(path)
    before = e.text()
    e.run("editor.select", start=len(before))
    for i in range(15):
        e.type(f"\n- item {i} of the list, typed by the soak test")
        e.key("Enter")
        e.key("Tab")
        e.type("a level deeper")
        e.key("Enter", shift=True)
    after = e.text()
    e.expect(len(after) > len(before) + 500, "typing didn't change the text")
    e.wait(2500)
    e.expect(not e.state()["unsaved"], "autosave didn't save")
    for _ in range(10):
        e.key("Z", ctrl=True)
    e.expect(e.text() != after, "undo didn't change the text")
    for _ in range(10):
        e.key("Z", ctrl=True, shift=True)
    e.run("file.save")


def big(e, notes, n):
    """A long file: typing, jumping and scrolling in it."""
    e.open(notes / "big.md")
    size = len(e.text())
    for part in range(8):
        e.run("editor.select", start=size * part // 8)
        e.type(f"typed in the middle {part} ")
        e.run("editor.insert", text="inserted ")
    for _ in range(8):
        e.key("Z", ctrl=True)
    for x in (500, 1000):
        for dy in (-3000, -9000, 6000, 20000):
            e.tool("scroll", x=x, y=400, dx=0, dy=dy)
    e.run("file.save")


def formatting(e, notes, n):
    """Every formatting command, and the toolbar's buttons."""
    e.open(notes / "edit/format.md")
    commands = [("format." + f, {}) for f in ("bold", "italic", "strike", "code", "link", "image")]
    commands += [("format.heading", {"level": level}) for level in range(7)]
    commands += [("format.list", {"kind": kind}) for kind in ("bullet", "numbered", "task")]
    for command, params in commands:
        before = e.text()
        at = before.index("make this")
        e.run("editor.select", start=at, end=at + 9)
        e.run(command, **params)
        e.expect(command == "format.heading" or e.text() != before, f"{command} didn't change the text")
        e.key("Z", ctrl=True)
    for x in (270, 302, 334, 366, 407, 438, 472, 508, 553, 592, 630):
        at = e.text().index("make this")
        e.run("editor.select", start=at, end=at + 9)
        e.click(x, 22)
        e.key("Z", ctrl=True)
    e.run("file.save")


def find(e, notes, n):
    """Find, replace, replace all, with undo and redo in between."""
    path = notes / "edit/find.md"
    e.open(path)
    before = e.text()
    for query, word in (("cat", "dog"), ("Item", "Thing")):
        e.run("editor.select", start=0)
        e.run("replace.open")
        e.click(380, 101)
        e.key("A", ctrl=True)
        e.type(query)
        e.expect(e.state()["find"]["matches"] == 200, f"{query} should be found 200 times")
        for _ in range(10):
            e.key("F3")
        e.click(410, 132)
        e.key("A", ctrl=True)
        e.type(word)
        e.click(671, 132)  # Replace all
        after = e.text()
        e.expect(after == before.replace(query, word), "Replace all gave another text")
        for _ in range(3):
            e.key("Z", ctrl=True)
            e.expect(e.text() == before, "undo after Replace all gave another text")
            e.key("Z", ctrl=True, shift=True)
            e.expect(e.text() == after, "redo after Replace all gave another text")
        e.key("Z", ctrl=True)
        for _ in range(4):
            e.click(591, 132)  # Replace
        for _ in range(4):
            e.key("Z", ctrl=True)
        e.run("find.close")
        e.run("editor.select", start=0, end=len(e.text()))
        e.run("editor.insert", text=before)
    e.run("file.save")


def preview(e, notes, n):
    """Pictures (local and web), scrolling, the outline and links."""
    for _ in range(3):
        e.open(notes / "pictures.md")
        e.wait(300)
        for dy in (-1200, -1200, 3000):
            e.tool("scroll", x=1000, y=400, dx=0, dy=dy)
        e.open(notes / "long.md")
        for dy in (-1500, -1500, 4000):
            e.tool("scroll", x=500, y=400, dx=0, dy=dy)
    e.run("sidebar.tab", tab="outline")
    for y in (127, 153, 205, 257):
        e.click(60, y)
    e.open(notes / "big.md")
    e.click(60, 205)
    e.run("sidebar.tab", tab="files")
    e.open(notes / "README.md")
    e.wait(200)
    e.click(852, 204)  # the link "the guide"
    e.expect(e.state()["file"].endswith("docs/guide.md"), "the preview's link didn't open the guide")


def layout(e, notes, n):
    """Views, word wrap, and the sidebar: hidden, dragged, hovered."""
    e.open(notes / "long.md")
    for _ in range(3):
        for view in ("editor", "preview", "split"):
            e.run("view.set", view=view)
        for part in ("view_editor", "view_preview", "view_split"):
            e.tool("click_part", part=part)
        e.key("Z", alt=True)
        e.key("Z", alt=True)
        for x in (400, 240):
            edge = e.ask("get_layout")["sidebar_edge"]
            e.tool("drag", from_x=edge["x"] + edge["width"] / 2, from_y=400, to_x=x, to_y=400)
        e.key("Backslash", ctrl=True)
        e.wait(300)
        e.tool("move_pointer", x=1, y=400)
        e.wait(600)
        e.key("Backslash", ctrl=True)
        e.wait(300)
    sidebar = e.state()["sidebar"]
    e.expect(sidebar["shown"] and sidebar["width"] == 240, f"the sidebar is {sidebar}")


def windows(e, notes, n):
    """The menu, Settings (with changes), About and Plugins."""
    env_dir = notes.dir.parent
    for _ in range(3):
        for window in ("menu", "settings", "about", "plugins"):
            e.run(f"{window}.open")
            e.tool("move_pointer", x=530, y=505)
            e.wait(200)
            e.run(f"{window}.close")
        e.run("settings.open")
        size = e.state()["settings"]["editor_font_size"]
        for _ in range(3):
            e.click(845, 316)  # Font size +
        e.expect(e.state()["settings"]["editor_font_size"] == size + 3, "the font size didn't grow")
        for _ in range(3):
            e.click(780, 316)  # Font size −
        e.run("settings.close")
        e.run("plugins.install_from", path=str(env_dir / "not-a-plugin.so"))
        e.run("plugins.close")
        e.run("plugins.install_from", path=str(env_dir / "data/md-editor/plugins/mcp.so"))
        e.key("Escape")  # not installed
        e.run("plugins.close")


def export(e, notes, n):
    """DOCX, in both page sizes, with pictures and with a long text."""
    for name in ("pictures.md", "big.md", "README.md"):
        e.open(notes / name)
        for page in ("a4", "letter"):
            out = notes.out / "soak.docx"
            e.run("export.docx", path=str(out), page=page)
            e.expect(out.exists() and out.stat().st_size > 1000, f"no DOCX of {name}")
            out.unlink(missing_ok=True)


def capture(e, notes, n):
    """Screenshots, and a short video."""
    e.open(notes / "README.md")
    for _ in range(5):
        e.tool("screenshot")
    if shutil.which("ffmpeg"):
        out = notes.out / "soak.mp4"
        e.tool("start_recording", path=str(out))
        e.tool("click_part", part="view_preview")
        e.wait(1000)
        e.tool("click_part", part="view_split")
        e.tool("stop_recording")
        out.unlink(missing_ok=True)


def outside(e, notes, n):
    """The open file is changed by another program."""
    path = notes / "docs/guide.md"
    e.open(path)
    for i in range(5):
        path.write_text(notes.texts[path] + f"\nChanged outside, {n}.{i}\n")
        e.wait(700)
    e.expect(f"Changed outside, {n}.4" in e.text(), "the change on disk wasn't loaded")


def new_files(e, notes, n):
    """Files, words and pictures md-editor hasn't seen before."""
    for i in range(3):
        path = notes / f"new-{n}-{i}.md"
        picture = notes / f"assets/new-{n}-{i}.png"
        picture.write_bytes(png(n * 3 + i, 320, 200))
        words = " ".join(f"wrod{n}x{i}x{w}" for w in range(100))
        path.write_text(f"# New {n}.{i}\n\n{words}\n\n![local](assets/{picture.name})\n\n![web]({notes.web}/new-{n}-{i}.png)\n")
        e.open(path)
        e.wait(400)
        e.type("typed")
        e.run("file.save")
        e.open(notes / "README.md")
        path.unlink()
        picture.unlink()


def naming(e, notes, n):
    """New files made with Ctrl+N, names that are taken, and changing one's mind."""
    e.open(notes / "docs/guide.md")
    for i in range(5):
        path = notes / f"docs/made-{n}-{i}.md"
        e.key("N", ctrl=True)
        e.type("guide")  # taken: Enter does nothing
        e.key("Enter")
        e.key("A", ctrl=True)
        e.type(path.stem)
        e.key("Enter")
        e.wait(200)
        e.expect(e.state()["file"] == str(path) and e.text() == "", f"{path.name} wasn't made")
        e.type("# Made")
        e.key("N", ctrl=True)
        e.type("never")
        e.key("Escape")
        e.run("file.save")
        e.open(notes / "docs/guide.md")
        path.unlink()
    e.open(notes / "README.md")


def file_menu(e, notes, n):
    """The file list's right-click menu: New Folder, Rename and Delete."""
    e.open(notes / "README.md")
    e.run("sidebar.tab", tab="files")
    x, y = 60, 127  # the first row below the open folder; the menu opens there

    def choose(dy):
        e.tool("click", x=x, y=y, button="secondary")
        e.wait(200)
        e.click(x + 40, y + dy)
        e.wait(200)

    for i in range(3):
        made, renamed = notes / f"0-made-{n}-{i}", notes / f"0-renamed-{n}-{i}"
        made.mkdir()  # sorts first, so it is that row
        e.wait(500)
        choose(52)
        e.type("inner")
        e.key("Enter")
        e.wait(200)
        e.expect((made / "inner").is_dir(), "New Folder made nothing")
        choose(91)
        e.type(renamed.name)
        e.key("Enter")
        e.wait(200)
        e.expect(renamed.is_dir() and not made.exists(), "Rename didn't rename")
        choose(160)
        e.key("Enter")  # means Cancel
        e.wait(200)
        e.expect(renamed.is_dir(), "Enter deleted the folder")
        shutil.rmtree(renamed)
        e.wait(300)


def links(e, notes, n):
    """A folder is renamed that another note links to: updated, then left."""
    e.open(notes / "README.md")
    e.run("sidebar.tab", tab="files")
    folder, note = notes / f"0-linked-{n}", notes / f"0-links-{n}.md"
    folder.mkdir()  # sorts first, so it is the first row
    (folder / "x.md").write_text("# X\n")
    note.write_text("".join(f"[x {i}](0-linked-{n}/x.md#x)\n" for i in range(50)))
    e.wait(500)
    for name, answer in ((f"0-updated-{n}", "Enter"), (f"0-left-{n}", "Escape")):
        before = note.read_text()
        e.tool("click", x=60, y=127, button="secondary")
        e.wait(200)
        e.click(100, 218)  # Rename
        e.wait(200)
        e.type(name)
        e.key("Enter")
        e.wait(700)
        e.key(answer)
        e.wait(300)
        renamed = folder.with_name(name)
        e.expect(renamed.is_dir(), "Rename didn't rename")
        after = before.replace(folder.name, name) if answer == "Enter" else before
        e.expect(note.read_text() == after, f"{answer} gave other links")
        folder = renamed
    note.unlink()
    shutil.rmtree(folder)
    e.wait(300)


def huge(e, notes, n):
    """A 1 MB note: edits, all of it selected, undo, and scrolling far."""
    path = notes / "huge.md"
    path.write_text("".join(f"## Section {i}\n\nLine **{i}** of a big note, with some text to scroll past.\n\n- item {i}\n\n" for i in range(11000)))
    e.open(path)
    before = e.text()
    for i in range(4):
        e.click(500, 200 + i * 60)
        e.type("word ")
        e.wait(1200)
    e.key("A", ctrl=True)
    e.wait(300)
    e.key("ArrowLeft")
    for _ in range(4):
        e.key("Z", ctrl=True)
        e.wait(200)
    e.expect(e.text() == before, "undo didn't bring the big note back")
    for x, dy in ((500, -400000), (1000, -100000), (1000, 900000)):
        e.tool("scroll", x=x, y=400, dx=0, dy=dy)
        e.wait(300)
    e.run("file.save")
    e.open(notes / "README.md")
    path.unlink()


GROUPS = [
    files, typing, big, formatting, find, preview, layout, windows, export, capture, outside, new_files, naming, file_menu, links,
    huge,
]


def rest(e, notes):
    """The state in which the memory is measured."""
    for window in ("menu", "settings", "about", "plugins", "find"):
        e.run(f"{window}.close")
    e.run("view.set", view="split")
    e.run("sidebar.tab", tab="files")
    e.open(notes / "README.md")
    notes.restore()
    e.tool("move_pointer", x=640, y=600)
    e.wait(1500)


# --- The verdict -------------------------------------------------------------


def windows_of(rounds, hours):
    """The rounds of the 2nd and of the last sixth of the run (6 hours: hour 2
    and hour 6). The first sixth is warm-up: caches and undo steps fill up."""
    sixth = hours / 6
    return (
        [r for r in rounds if sixth <= r["hours"] < 2 * sixth],
        [r for r in rounds if r["hours"] >= 5 * sixth],
    )


def judge(rounds, hours, max_growth, stopped, errors):
    """Returns (result, reasons, growth per measured value)."""
    early, late = windows_of(rounds, hours)
    growth = {}
    if early and late:
        for name in ("memory", "gpu", "threads", "files"):
            a, b = (statistics.median(r[name] for r in part) for part in (early, late))
            growth[name] = (a, b)
    reasons = []
    if stopped:
        reasons.append(stopped)
    if errors:
        reasons.append(f"{errors} steps gave an error or an unexpected result")
    if reasons:
        return "fail", reasons, growth
    if hours < MIN_HOURS or len(early) < 3 or len(late) < 3:
        return "no verdict", ["The run was too short to tell a leak from the warm-up."], growth
    for name, limit in (("memory", max_growth), ("gpu", max_growth), ("threads", MAX_THREADS_GROWTH), ("files", MAX_FILES_GROWTH)):
        a, b = growth[name]
        if b - a > limit:
            reasons.append(f"{LABELS[name]} grew from {show(name, a)} to {show(name, b)}, more than {show(name, limit)}")
    return ("fail" if reasons else "pass"), reasons, growth


LABELS = {"memory": "Memory", "gpu": "Graphics memory", "threads": "Threads", "files": "Open files"}


def show(name, value):
    return f"{value / MB:.1f} MB" if name in ("memory", "gpu") else f"{value:.0f}"


def report(path, args, rounds, by_group, result, reasons, growth, editor, exit_code, version):
    lines = [f"# md-editor soak test, {time.strftime('%Y-%m-%d %H:%M')}", ""]
    ran = rounds[-1]["hours"] if rounds else 0
    lines += [f"{version}, {ran:.2f} of {args.hours:g} hours, {len(rounds)} rounds" + (f", only: {args.only}" if args.only else ""), ""]
    lines += [f"**Result: {result}**", ""] + [f"- {r}" for r in reasons] + [""]
    if growth:
        lines += ["| | 2nd sixth (median) | Last sixth (median) | Change |", "|---|---:|---:|---:|"]
        for name, (a, b) in growth.items():
            note = " (not reported by the driver)" if name == "gpu" and not b else ""
            lines.append(f"| {LABELS[name]}{note} | {show(name, a)} | {show(name, b)} | {'+' if b >= a else '−'}{show(name, abs(b - a))} |")
        lines.append("")
    lines += [f"Highest memory at any moment: {editor.peak / MB:.0f} MB. Exit code after closing: {exit_code}.", ""]
    if rounds:
        lines += ["## Memory over time", "", "| Time | Rounds | Memory (median) | Threads | Open files | Virtual display |", "|---|---:|---:|---:|---:|---:|"]
        step = max(ran / 12, 1e-9)
        for i in range(12):
            part = [r for r in rounds if i * step < r["hours"] <= (i + 1) * step]
            if part:
                m = {k: statistics.median(r[k] for r in part) for k in ("memory", "threads", "files", "display")}
                lines.append(f"| to {(i + 1) * step:.2f} h | {len(part)} | {m['memory'] / MB:.1f} MB | {m['threads']:.0f} | {m['files']:.0f} | {m['display'] / MB:.0f} MB |")
        lines += ["", "## Where memory changed", "",
                  "Net change over all rounds after the first sixth. A leak shows as a large number that belongs to one group; run that group alone with `--only` to be sure.", "",
                  "| Group | Does | Net change |", "|---|---|---:|"]
        for group in GROUPS:
            if group.__name__ in by_group:
                lines.append(f"| {group.__name__} | {group.__doc__} | {by_group[group.__name__] / MB:+.1f} MB |")
        lines.append("")
    if editor.errors:
        lines += [f"## Problems ({len(editor.errors)})", ""] + [f"- {e[:300]}" for e in editor.errors[:30]] + [""]
    path.write_text("\n".join(lines))


# --- The run -----------------------------------------------------------------


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--hours", type=float, default=6, help="how long (default 6)")
    parser.add_argument("--only", default="", metavar="GROUPS", help="only these groups, separated by commas: " + ", ".join(g.__name__ for g in GROUPS))
    parser.add_argument("--max-growth", type=int, default=20, metavar="MB", help="growth that is a leak (default 20)")
    parser.add_argument("--memory-limit", type=int, default=1024, metavar="MB", help="stop md-editor above this (default 1024)")
    args = parser.parse_args()
    names = [g.strip() for g in args.only.split(",") if g.strip()]
    groups = [g for g in GROUPS if not names or g.__name__ in names]
    if unknown := set(names) - {g.__name__ for g in GROUPS}:
        parser.error(f"unknown groups: {', '.join(sorted(unknown))}")

    env_dir = pathlib.Path(os.environ.get("AI_TEST_DIR") or pathlib.Path(os.environ.get("XDG_RUNTIME_DIR", "/tmp")) / "md-editor-ai-test-env")
    if not (env_dir / "notes").is_dir():
        parser.error("no test environment: run scripts/ai-test-env.sh up first")
    exe = pathlib.Path(os.environ.get("MD_EDITOR") or REPO / "target/release/md-editor")
    if not exe.is_file():
        parser.error(f"{exe} is missing: run cargo build --release first")
    display = (env_dir / "kwin.pid").read_text().strip() if (env_dir / "kwin.pid").exists() else None

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Pictures)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    notes = Notes(env_dir, f"http://127.0.0.1:{server.server_port}")
    base = REPO / "tests/ai/reports" / time.strftime("%Y-%m-%d-%H%M-soak")
    base.parent.mkdir(exist_ok=True)

    # Keeps the computer awake for as long as this runs.
    awake = None
    if shutil.which("systemd-inhibit"):
        awake = subprocess.Popen(["systemd-inhibit", "--what=sleep:idle", "--who=md-editor soak test", "--why=Testing for hours", "cat"],
                                 stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

    def stop(*_):
        raise KeyboardInterrupt

    signal.signal(signal.SIGTERM, stop)
    rounds, by_group, stopped, exit_code = [], {}, None, "none"
    version = subprocess.run([exe, "--version"], capture_output=True, text=True, timeout=10).stdout.strip()
    with open(env_dir / "soak.log", "wb") as log, open(f"{base}.csv", "w", newline="") as table:
        rows = csv.writer(table)
        rows.writerow(["round", "hours", "memory_mb", "gpu_mb", "threads", "open_files", "display_mb"] + [g.__name__ + "_mb" for g in groups])
        editor = Editor(exe, env_dir, log, args.memory_limit * MB)
        start = time.monotonic()
        try:
            editor.run("folder.open", path=str(notes.dir))
            rest(editor, notes)
            editor.screenshot(pathlib.Path(f"{base}-start.png"))
            print(f"Running for {args.hours:g} hours; process {editor.pid}, report {base}.md", flush=True)
            while (time.monotonic() - start) / 3600 < args.hours:
                n = len(rounds) + 1
                changes, before = [], memory(editor.pid)
                for group in groups:
                    group(editor, notes, n)
                    rest(editor, notes)
                    now = memory(editor.pid)
                    changes.append(now - before)
                    before = now
                hours = (time.monotonic() - start) / 3600
                row = {"hours": hours, "display": display_memory(display) if display else 0, **measure(editor.pid)}
                rounds.append(row)
                if hours > args.hours / 6:
                    for group, change in zip(groups, changes):
                        by_group[group.__name__] = by_group.get(group.__name__, 0) + change
                rows.writerow([n, f"{hours:.3f}", f"{row['memory'] / MB:.1f}", f"{row['gpu'] / MB:.1f}", row["threads"], row["files"], f"{row['display'] / MB:.1f}"] + [f"{c / MB:.1f}" for c in changes])
                table.flush()
                print(f"round {n}, {hours:.2f} h: {row['memory'] / MB:.1f} MB, {row['threads']} threads, {row['files']} files", flush=True)
            editor.screenshot(pathlib.Path(f"{base}-end.png"))
        except (Stopped, OSError) as e:
            stopped = str(e)
        except KeyboardInterrupt:
            stopped = "The run was stopped before its end"
        if editor.process.poll() is None:
            exit_code = editor.close()
            if exit_code != 0 and not stopped:
                stopped = f"md-editor didn't close normally (exit code {exit_code})"
    if awake:
        awake.stdin.close()
    result, reasons, growth = judge(rounds, args.hours, args.max_growth * MB, stopped, len(editor.errors))
    report(pathlib.Path(f"{base}.md"), args, rounds, by_group, result, reasons, growth, editor, exit_code, version)
    print(f"Result: {result}. " + " ".join(reasons) + f"\n{base}.md", flush=True)
    return {"pass": 0, "fail": 1}.get(result, 2)


if __name__ == "__main__":
    sys.exit(main())
