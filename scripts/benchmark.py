#!/usr/bin/env python3
"""Measures md-editor: start time, memory and speed with notes of several sizes.

    cargo build --release
    AI_TEST_DISPLAY=desktop scripts/ai-test-env.sh up
    scripts/benchmark.py            # writes docs/benchmarks/<version>.json
    scripts/ai-test-env.sh down

It uses the AI tests' throwaway notes and settings, and md-editor's own MCP
plugin to type and click. Windows open and close on your screen for about 15
minutes, drawn with OpenGL as usual. Leave the computer alone meanwhile, and
close other programs first: they slow it down. Without AI_TEST_DISPLAY=desktop
the window is hidden and drawn with Vulkan instead.
"""

import argparse
import importlib.util
import json
import os
import pathlib
import platform
import re
import select
import statistics
import subprocess
import time

HERE = pathlib.Path(__file__).resolve().parent
REPO = HERE.parent
spec = importlib.util.spec_from_file_location("soak", HERE / "ai-soak-test.py")
soak = importlib.util.module_from_spec(spec)
spec.loader.exec_module(soak)
MB = soak.MB

SECTION = "## Section {0}\n\nLine **{0}** of a big note, with some text to scroll past.\n\n- item {0}\n\n"
SIZES = {"1 MB note": 11_000, "5 MB note": 54_000}


def pss(pid):
    """Memory including this program's share of what it has in common with others."""
    text = pathlib.Path(f"/proc/{pid}/smaps_rollup").read_text()
    return int(re.search(r"^Pss:\s+(\d+)", text, re.M)[1]) * 1024


def environment(env_dir):
    env = dict(os.environ)
    for name in ("config", "state", "data", "cache"):
        env[f"XDG_{name.upper()}_HOME"] = str(env_dir / name)
    if (env_dir / "kwin.pid").exists():
        env.update(WAYLAND_DISPLAY=soak.SOCKET, WGPU_BACKEND="vulkan")
    return env


def start_time(exe, env_dir):
    """Milliseconds until the window's first picture is handed over, with the
    note that was open last time. The program is in the disk cache already."""
    env = environment(env_dir) | {"WAYLAND_DEBUG": "1"}
    began = time.monotonic()
    process = subprocess.Popen([str(exe)], env=env, stdin=subprocess.DEVNULL,
                               stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
    seen, attached = b"", False
    try:
        while time.monotonic() - began < 20:
            if not select.select([process.stderr], [], [], 1)[0]:
                continue
            data = os.read(process.stderr.fileno(), 65536)
            now = time.monotonic()
            if not data:
                break
            lines = (seen + data).split(b"\n")
            seen = lines.pop()
            for line in lines:
                if re.search(rb"wl_surface[@#]\d+\.attach\(wl_buffer", line):
                    attached = True
                elif attached and re.search(rb"wl_surface[@#]\d+\.commit", line):
                    return (now - began) * 1000
        raise SystemExit("md-editor drew nothing")
    finally:
        process.terminate()
        process.wait(10)
        process.stderr.close()


def key_times(e, count):
    """Milliseconds until a typed letter is handled and drawn, for each letter."""
    times = []
    for i in range(count):
        began = time.monotonic()
        e.key("ABCDEFGH"[i % 8])
        times.append((time.monotonic() - began) * 1000)
        e.wait(150)
    return times


def summary(values):
    ordered = sorted(values)
    return {"median": round(statistics.median(ordered), 1), "lowest": round(ordered[0], 1),
            "highest": round(ordered[-1], 1), "all": [round(v, 1) for v in values]}


def about_computer():
    cpu = re.search(r"model name\s*:\s*(.*)", pathlib.Path("/proc/cpuinfo").read_text())
    memory = int(re.search(r"MemTotal:\s+(\d+)", pathlib.Path("/proc/meminfo").read_text())[1])
    release = platform.freedesktop_os_release()
    return {"processor": cpu[1].strip() if cpu else "unknown", "memory_gb": round(memory / 1e6),
            "system": release.get("PRETTY_NAME", "Linux")}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--runs", type=int, default=5, help="how often memory and speed are measured (default 5)")
    args = parser.parse_args()
    env_dir = pathlib.Path(os.environ.get("AI_TEST_DIR") or pathlib.Path(os.environ.get("XDG_RUNTIME_DIR", "/tmp")) / "md-editor-ai-test-env")
    hidden = (env_dir / "kwin.pid").exists()  # else AI_TEST_DISPLAY=desktop
    if not (env_dir / "notes").exists():
        parser.error("no test environment: run scripts/ai-test-env.sh up first")
    exe = pathlib.Path(os.environ.get("MD_EDITOR") or REPO / "target/release/md-editor")
    notes = env_dir / "notes"
    paths = {"Small note": notes / "README.md"}
    for name, sections in SIZES.items():
        paths[name] = notes / f"{name.split()[0]}mb.md"
        paths[name].write_text("".join(SECTION.format(i) for i in range(sections)))
    originals = {path: path.read_text() for path in paths.values()}

    version = subprocess.run([str(exe), "--version"], capture_output=True, text=True).stdout.split()[-1]
    result = {"version": version, "computer": about_computer(),
              "graphics": "Vulkan, on a hidden display" if hidden else "OpenGL, on the desktop", "runs": args.runs, "program_mb": round(exe.stat().st_size / 1e6, 1)}
    log = open(env_dir / "benchmark.log", "w")
    result["start_ms"] = {}
    for name, path in paths.items():
        e = soak.Editor(exe, env_dir, log, 3000 * MB)
        e.open(path)
        e.wait(2000)
        e.close()  # the next start opens it again
        start_time(exe, env_dir)
        result["start_ms"][name] = summary([start_time(exe, env_dir) for _ in range(20)])
    print("start", {k: v["median"] for k, v in result["start_ms"].items()}, flush=True)

    raw = {name: {"bytes": len(originals[path].encode()), "open": [], "open_shared": [], "edited": [], "left": [], "open_ms": [], "key_ms": []}
           for name, path in paths.items()}
    for run in range(args.runs):
        for name, path in paths.items():
            for p, text in originals.items():
                p.write_text(text)
            e = soak.Editor(exe, env_dir, log, 3000 * MB)
            e.open(notes / "docs/guide.md")
            e.wait(2000)
            r = raw[name]
            began = time.monotonic()
            e.open(path)
            for _ in range(2):  # answered between frames, so it is drawn by then
                e.ask("get_layout")
            r["open_ms"].append((time.monotonic() - began) * 1000)
            e.wait(3000)
            r["open"].append(soak.memory(e.pid) / MB)
            r["open_shared"].append(pss(e.pid) / MB)
            e.click(500, 300)
            e.wait(1500)
            r["key_ms"] += key_times(e, 20)
            for i in range(20):
                e.type("word ")
                e.click(500, 200 + i % 10 * 40)
                e.wait(1200)
            e.wait(3000)
            r["edited"].append(soak.memory(e.pid) / MB)
            e.run("file.save")
            e.open(notes / "docs/guide.md")
            e.wait(3000)
            r["left"].append(soak.memory(e.pid) / MB)
            if e.errors:
                raise SystemExit(f"problems: {e.errors}")
            e.close()
            print(f"run {run + 1}, {name}:", {k: round(statistics.median(v), 1) for k, v in r.items() if k != "bytes"}, flush=True)
    result["notes"] = {name: {k: v if k == "bytes" else summary(v) for k, v in r.items()} for name, r in raw.items()}

    out = REPO / "docs/benchmarks"
    out.mkdir(exist_ok=True)
    (out / f"{version}.json").write_text(json.dumps(result, indent=1) + "\n")
    print(out / f"{version}.json")


if __name__ == "__main__":
    main()
