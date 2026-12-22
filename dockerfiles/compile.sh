#!/bin/sh
# Runs inside the build container (build.Dockerfile) with the repository
# mounted at /src. Compiles the release binary and copies it to dist/.
set -eu
cd /src

# A target folder of its own, so the container's build never mixes with
# builds made on the host (which may link a newer glibc).
cargo build --release --locked --target-dir target/container

mkdir -p dist
cp target/container/release/md-editor dist/md-editor
echo "Built dist/md-editor"

# Docker runs as root: hand the files back to the user who started it.
# (Podman runs rootless, so its files already belong to that user.)
if [ -n "${HOST_UID:-}" ]; then
    chown -R "$HOST_UID:${HOST_GID:-$HOST_UID}" dist target/container
fi
