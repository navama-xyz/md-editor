#!/bin/sh
# Builds the packages in dist/ with containers (RD NFR-08, NFR-09): the first
# compiles the binary, then one for each format packages that same binary:
#   dist/md-editor-<version>-linux-x86_64.rpm
#   dist/md-editor-<version>-linux-x86_64.deb
# Needs only Podman or Docker; no Rust or packaging tools on this machine.
#
# Usage: scripts/build-packages.sh all|rpm|deb [VERSION]
#   VERSION  the version tag to build, e.g. v0.2.0 (RD D-047); it is shown in
#            the app and names the packages. Without it, Cargo.toml's version.
# scripts/build-rpm.sh and scripts/build-deb.sh build one of them.
# Set CONTAINER_ENGINE=docker (or podman) to choose; by default Podman is
# used when installed, otherwise Docker.
#
# The containers run ready-made images from Docker Hub (RD D-048), which are
# pulled, not built. The .deb uses Debian's own image. To try others, such as
# images built locally from dockerfiles/, set BUILD_IMAGE, RPM_IMAGE and
# DEB_IMAGE, e.g. BUILD_IMAGE=localhost/md-editor-build.
set -eu
cd "$(dirname "$0")/.."

case "${1:-}" in
    all) formats="rpm deb" ;;
    rpm|deb) formats=$1 ;;
    *) echo "Usage: scripts/build-packages.sh all|rpm|deb [VERSION]" >&2; exit 1 ;;
esac

version=${2:-}
version=${version#v}
version=${version#V}
if [ -n "$version" ] && ! printf '%s' "$version" | grep -Eq '^[0-9][0-9A-Za-z.+~]*$'; then
    echo "Not a version: $2 (use e.g. v0.2.0; no '-' or spaces)" >&2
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
deb_image=${DEB_IMAGE:-docker.io/library/debian:12-slim}

images=$build_image
for format in $formats; do
    case "$format" in
        rpm) images="$images $rpm_image" ;;
        deb) images="$images $deb_image" ;;
    esac
done

echo "==> Getting the container images ($engine)"
for image in $images; do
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

echo "==> Compiling md-editor ${version:-(version from Cargo.toml)}"
# Downloaded crates are kept in a volume, so later builds don't fetch them again.
$run -v md-editor-cargo-registry:/opt/cargo/registry "$build_image"

for format in $formats; do
    echo "==> Building the .$format"
    case "$format" in
        rpm) $run "$rpm_image" ;;
        deb) $run -w /src "$deb_image" sh packaging/build-deb.sh ;;
    esac
done

ls -l dist
