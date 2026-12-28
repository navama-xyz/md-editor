#!/bin/sh
# Prepares an isolated environment for md-editor's AI test cases
# (tests/ai/RUNNER.md, RD v0.12 phase 21): a fresh copy of the sample notes,
# empty settings / session / plugin folders with the MCP plugin installed,
# and a hidden virtual display, so tests never touch your own files, settings
# or screen, and run while the screen is locked (RD D-084).
#
# Usage:
#   scripts/ai-test-env.sh up       # prepare (again, from scratch) and print the MCP config
#   scripts/ai-test-env.sh config   # print the MCP config again
#   scripts/ai-test-env.sh down     # stop the virtual display, remove the environment
#
# Settings (environment variables):
#   MD_EDITOR             md-editor to test (default: this repo's target/release/md-editor,
#                         else md-editor on PATH). It must support --mcp (0.1.2 or later).
#   MCP_PLUGIN_VERSION    the published plugin to install (default 0.1.1)
#   MCP_PLUGIN            a local plugin .so to install instead of downloading one
#   AI_TEST_DIR           where the environment goes (default $XDG_RUNTIME_DIR/md-editor-ai-test-env)
#   AI_TEST_DISPLAY       "virtual" (default: kwin_wayland --virtual) or "desktop" (your screen)
set -eu
cd "$(dirname "$0")/.."
repo=$(pwd)

plugin_version=${MCP_PLUGIN_VERSION:-0.1.1}
dir=${AI_TEST_DIR:-${XDG_RUNTIME_DIR:-/tmp}/md-editor-ai-test-env}
socket=md-editor-ai-test
socket_path=${XDG_RUNTIME_DIR:-/tmp}/$socket
display=${AI_TEST_DISPLAY:-virtual}

if [ -n "${MD_EDITOR:-}" ]; then
    editor=$MD_EDITOR
elif [ -x "$repo/target/release/md-editor" ]; then
    editor="$repo/target/release/md-editor"
else
    editor=$(command -v md-editor || echo md-editor)
fi

config() {
    if [ "$display" = virtual ]; then
        wayland="\"WAYLAND_DISPLAY\": \"$socket\", \"WGPU_BACKEND\": \"vulkan\", "
    else
        wayland=""
    fi
    cat <<EOF
{ "mcpServers": { "md-editor-test": {
    "command": "$editor",
    "args": ["--mcp"],
    "env": { $wayland"XDG_CONFIG_HOME": "$dir/config", "XDG_STATE_HOME": "$dir/state",
             "XDG_DATA_HOME": "$dir/data", "XDG_CACHE_HOME": "$dir/cache" } } } }
EOF
    echo
    echo "Sample notes:  $dir/notes"
    echo "Not a plugin:  $dir/not-a-plugin.so"
    echo "Reports go to: $repo/tests/ai/reports/"
}

# True while the KWin this script started is running.
kwin_runs() {
    [ -s "$dir/kwin.pid" ] && [ "$(cat "/proc/$(cat "$dir/kwin.pid")/comm" 2>/dev/null)" = kwin_wayland ]
}

down() {
    if kwin_runs; then
        kill "$(cat "$dir/kwin.pid")" 2>/dev/null || true
        tries=0
        while kwin_runs; do
            tries=$((tries + 1))
            if [ "$tries" -gt 50 ]; then
                echo "The virtual display (process $(cat "$dir/kwin.pid")) doesn't stop." >&2
                exit 1
            fi
            sleep 0.1
        done
    fi
    rm -rf "$dir"
}

# KWin gets its own D-Bus session and settings folders. On your session's bus it
# would share your desktop's shortcut service, and stopping it would switch off
# your desktop's shortcuts (Alt+Tab). The bus has no service folders, so KWin
# can't start desktop helpers (portals, wallet) that would outlive it.
start_display() {
    for tool in kwin_wayland dbus-run-session flock; do
        if ! command -v "$tool" >/dev/null 2>&1; then
            echo "$tool is needed for the virtual display (or set AI_TEST_DISPLAY=desktop)." >&2
            exit 1
        fi
    done
    # A Wayland server holds a lock on this file for as long as it runs.
    if [ -e "$socket_path.lock" ] && ! flock -n "$socket_path.lock" true; then
        echo "Another virtual display already uses $socket_path. Stop it first." >&2
        exit 1
    fi
    echo "==> Starting a virtual display ($socket)"
    mkdir -p "$dir/kwin/config" "$dir/kwin/state" "$dir/kwin/data" "$dir/kwin/cache"
    cat > "$dir/kwin/bus.conf" <<EOF
<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
  <type>session</type>
  <listen>unix:tmpdir=/tmp</listen>
  <auth>EXTERNAL</auth>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow eavesdrop="true"/>
    <allow own="*"/>
  </policy>
</busconfig>
EOF
    XDG_CONFIG_HOME="$dir/kwin/config" XDG_STATE_HOME="$dir/kwin/state" \
        XDG_DATA_HOME="$dir/kwin/data" XDG_CACHE_HOME="$dir/kwin/cache" \
        nohup dbus-run-session --config-file="$dir/kwin/bus.conf" -- sh -c 'echo $$ > "$1"; shift; exec "$@"' sh "$dir/kwin.pid" \
        kwin_wayland --virtual --no-lockscreen --socket "$socket" --width 1400 --height 900 \
        > "$dir/kwin.log" 2>&1 < /dev/null &
    sleep 2
    tries=0
    while kwin_runs && [ ! -S "$socket_path" ] && [ "$tries" -lt 80 ]; do
        tries=$((tries + 1))
        sleep 0.1
    done
    if ! kwin_runs || [ ! -S "$socket_path" ]; then
        echo "The virtual display didn't start. The end of $dir/kwin.log:" >&2
        tail -n 10 "$dir/kwin.log" >&2
        exit 1
    fi
}

up() {
    down
    mkdir -p "$dir/config" "$dir/state/md-editor" "$dir/cache" "$dir/data/md-editor/plugins" "$dir/out"
    cp -r tests/ai/fixtures/notes "$dir/notes"
    cp tests/ai/fixtures/not-a-plugin.so "$dir/not-a-plugin.so"
    # md-editor opens the sample notes, README.md, in Split view with the sidebar shown.
    cat > "$dir/state/md-editor/session" <<EOF
folder = $dir/notes
file = $dir/notes/README.md
cursor = 0
scroll = 0
window = 1280 800
maximized = false
sidebar = files
sidebar_width = 240
sidebar_shown = true
view = split
EOF

    # The MCP plugin: the published release (checked against its SHA256SUMS), or a local file.
    if [ -n "${MCP_PLUGIN:-}" ]; then
        cp "$MCP_PLUGIN" "$dir/data/md-editor/plugins/mcp.so"
        echo "==> Plugin: $MCP_PLUGIN"
    else
        name="md-editor-mcp-plugin-$plugin_version-linux-x86_64.so"
        base="https://github.com/navama-xyz/md-editor-mcp-plugin/releases/download/v$plugin_version"
        echo "==> Downloading the MCP plugin $plugin_version"
        (cd "$dir" && curl -fsSLO "$base/$name" && curl -fsSLO "$base/SHA256SUMS" && sha256sum -c SHA256SUMS)
        mv "$dir/$name" "$dir/data/md-editor/plugins/mcp.so"
        rm "$dir/SHA256SUMS"
    fi

    if [ "$display" = virtual ]; then
        start_display
    fi
    echo "==> Ready. Give the agent this MCP server:"
    echo
    config
}

case "${1:-}" in
    up) up ;;
    down) down; echo "Removed $dir" ;;
    config) config ;;
    *) echo "Usage: scripts/ai-test-env.sh up | config | down" >&2; exit 1 ;;
esac
