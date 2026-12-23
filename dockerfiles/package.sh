#!/bin/sh
# Runs inside the rpm container (rpm.Dockerfile) with the repository mounted
# at /src. Packages dist/md-editor into dist/md-editor-<version>-linux-x86_64.rpm.
set -eu
cd /src

if [ ! -x dist/md-editor ]; then
    echo "dist/md-editor is missing: run the build container first." >&2
    exit 1
fi

# The version tag given to the build (MD_EDITOR_VERSION, RD D-047), or
# Cargo.toml's version (D-041).
version=${MD_EDITOR_VERSION:-}
version=${version#v}
version=${version#V}
if [ -z "$version" ]; then
    version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
fi
if [ -z "$version" ]; then
    echo "Could not read the version from Cargo.toml." >&2
    exit 1
fi

desktop-file-validate packaging/md-editor.desktop

topdir=$(mktemp -d)
rpmbuild -bb \
    --define "_topdir $topdir" \
    --define "app_version $version" \
    --define "src_dir /src" \
    packaging/md-editor.spec

out="dist/md-editor-$version-linux-x86_64.rpm"
cp "$topdir/RPMS/x86_64/md-editor-$version-1.x86_64.rpm" "$out"
rm -rf "$topdir"
echo "Built $out"

# Docker runs as root: hand the file back to the user who started it.
if [ -n "${HOST_UID:-}" ]; then
    chown "$HOST_UID:${HOST_GID:-$HOST_UID}" "$out"
fi
