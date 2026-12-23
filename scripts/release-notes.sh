#!/bin/sh
# Prints the CHANGELOG.md section for a version, for a GitHub Release's notes.
#
# Usage: scripts/release-notes.sh v0.1.0
# Prints the "## [0.1.0]" section; when there is none yet, the
# "## [Unreleased]" section, with a warning on stderr.
set -eu
cd "$(dirname "$0")/.."

version=${1:?usage: scripts/release-notes.sh v0.1.0}
version=${version#v}
version=${version#V}

# The lines after "## [<name>]" up to the next "## [" heading.
section() {
    awk -v name="$1" '
        index($0, "## [" name "]") == 1 { found = 1; next }
        found && /^## \[/ { exit }
        found { print }
    ' CHANGELOG.md
}

notes=$(section "$version")
if [ -z "$(printf '%s' "$notes" | tr -d '[:space:]')" ]; then
    echo "CHANGELOG.md has no [$version] section; using [Unreleased]." >&2
    notes=$(section "Unreleased")
fi
printf '%s\n' "$notes"
