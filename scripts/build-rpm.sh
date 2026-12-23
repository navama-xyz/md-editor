#!/bin/sh
# Builds dist/md-editor-<version>-linux-x86_64.rpm with two containers
# (RD NFR-08, NFR-09): the first compiles the binary, the second packages it.
# Needs only Podman or Docker; no Rust or rpm tools on this machine.
#
# Usage: scripts/build-rpm.sh [VERSION]
#   VERSION  the version tag to build, e.g. v0.2.0 (RD D-047); it is shown in
#            the app and names the .rpm. Without it, Cargo.toml's version.
# Set CONTAINER_ENGINE=docker (or podman) to choose; by default Podman is
# used when installed, otherwise Docker.
#
# The two containers run ready-made images from Docker Hub (RD D-048), which
# are pulled, not built. To try images built locally from dockerfiles/, set
# BUILD_IMAGE and RPM_IMAGE, e.g. BUILD_IMAGE=localhost/md-editor-build.
set -eu
cd "$(dirname "$0")/.."

version=${1:-}
version=${version#v}
version=${version#V}
if [ -n "$version" ] && ! printf '%s' "$version" | grep -Eq '^[0-9][0-9A-Za-z.+~]*$'; then
    echo "Not a version: $1 (use e.g. v0.2.0; no '-' or spaces)" >&2
    exit 1
fi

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
if [ -n "$version" ]; then
    run="$run -e MD_EDITOR_VERSION=$version"
fi
if [ "$engine" = docker ]; then
    # Docker runs as root: the containers give the files back to this user.
    run="$run -e HOST_UID=$(id -u) -e HOST_GID=$(id -g)"
fi

build_image=${BUILD_IMAGE:-docker.io/zukidocker/navama:md-editor-build}
rpm_image=${RPM_IMAGE:-docker.io/zukidocker/navama:md-editor-rpm}

echo "==> Getting the container images ($engine)"
for image in "$build_image" "$rpm_image"; do
    case "$image" in
        localhost/*) ;;  # built on this machine: nothing to pull
        *)
            if ! $engine pull -q "$image" >/dev/null; then
                # Offline, or a stale Docker Hub login: use the copy here, if any.
                if $engine image exists "$image" 2>/dev/null || $engine image inspect "$image" >/dev/null 2>&1; then
                    echo "Could not pull $image; using the copy on this machine." >&2
                else
                    echo "Could not pull $image." >&2
                    echo "If you are logged in to docker.io, try: $engine logout docker.io" >&2
                    exit 1
                fi
            fi
            ;;
    esac
done

echo "==> 1/2 Compiling md-editor ${version:-(version from Cargo.toml)}"
# Downloaded crates are kept in a volume, so later builds don't fetch them again.
$run -v md-editor-cargo-registry:/opt/cargo/registry "$build_image"

echo "==> 2/2 Building the .rpm"
$run "$rpm_image"

ls -l dist/*.rpm
