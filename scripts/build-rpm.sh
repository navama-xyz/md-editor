#!/bin/sh
# Builds dist/md-editor-<version>-linux-x86_64.rpm with two containers
# (RD NFR-08, NFR-09): the first compiles the binary, the second packages it.
# Needs only Podman or Docker; no Rust or rpm tools on this machine.
#
# Usage: scripts/build-rpm.sh
# Set CONTAINER_ENGINE=docker (or podman) to choose; by default Podman is
# used when installed, otherwise Docker.
set -eu
cd "$(dirname "$0")/.."

engine=${CONTAINER_ENGINE:-}
if [ -z "$engine" ]; then
    if command -v podman >/dev/null 2>&1; then
        engine=podman
    elif command -v docker >/dev/null 2>&1; then
        engine=docker
    else
        echo "Podman or Docker is needed: sudo dnf install podman" >&2
        exit 1
    fi
fi

# ":z" lets the container use the folder when SELinux is on (Fedora, RHEL).
run="$engine run --rm -v $PWD:/src:z"
if [ "$engine" = docker ]; then
    # Docker runs as root: the containers give the files back to this user.
    run="$run -e HOST_UID=$(id -u) -e HOST_GID=$(id -g)"
fi

echo "==> Preparing the containers ($engine)"
$engine build -t md-editor-build -f dockerfiles/build.Dockerfile dockerfiles
$engine build -t md-editor-rpm -f dockerfiles/rpm.Dockerfile dockerfiles

echo "==> 1/2 Compiling md-editor"
# Downloaded crates are kept in a volume, so later builds don't fetch them again.
$run -v md-editor-cargo-registry:/opt/cargo/registry md-editor-build

echo "==> 2/2 Building the .rpm"
$run md-editor-rpm

ls -l dist/*.rpm
