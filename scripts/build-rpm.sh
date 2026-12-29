#!/bin/sh
# Builds dist/md-editor-<version>-linux-x86_64.rpm. Usage and settings:
# scripts/build-packages.sh.
exec "$(dirname "$0")/build-packages.sh" rpm "$@"
