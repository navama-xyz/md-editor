#!/bin/sh
# Builds dist/md-editor-<version>-linux-x86_64.deb. Usage and settings:
# scripts/build-packages.sh.
exec "$(dirname "$0")/build-packages.sh" deb "$@"
