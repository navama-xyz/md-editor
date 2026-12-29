# Container 1 of 2: compiles the md-editor release binary.
#
# It is built on a RHEL 9 compatible base (AlmaLinux 9), so the binary only
# needs RHEL 9's glibc and runs on RHEL 9 and later, AlmaLinux, Rocky Linux,
# CentOS Stream 9 and later, and current Fedora (RD NFR-06, D-040).
#
# scripts/build-packages.sh runs the published image built from this file,
# docker.io/zukidocker/navama:md-editor-build (RD D-048). To rebuild it (the owner
# pushes it):
#   podman build -t docker.io/zukidocker/navama:md-editor-build -f dockerfiles/build.Dockerfile dockerfiles
# Output of a run: dist/md-editor

FROM docker.io/library/almalinux:9

# The Rust release to build with (Cargo.toml's rust-version is the minimum).
ARG RUST_VERSION=1.100.1

# gcc links the binary and compiles ring (TLS crypto); nothing else is
# linked: the window system and OpenGL libraries are loaded at run time.
RUN dnf -y install gcc && dnf clean all

ENV RUSTUP_HOME=/opt/rustup \
    CARGO_HOME=/opt/cargo \
    PATH=/opt/cargo/bin:$PATH
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
      | sh -s -- -y --no-modify-path --profile minimal --default-toolchain "$RUST_VERSION" \
    && rustc --version

COPY compile.sh /usr/local/bin/md-editor-compile
WORKDIR /src
CMD ["md-editor-compile"]
