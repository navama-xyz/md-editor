# Container 2 of 2: packages dist/md-editor (made by build.Dockerfile) into
# dist/md-editor-<version>-linux-x86_64.rpm (RD NFR-06, NFR-07).
#
# scripts/build-packages.sh runs the published image built from this file,
# docker.io/zukidocker/navama:md-editor-rpm (RD D-048). To rebuild it (the
# owner pushes it), from the repository root:
#   podman build -t docker.io/zukidocker/navama:md-editor-rpm -f dockerfiles/rpm.Dockerfile dockerfiles

FROM docker.io/library/almalinux:9

RUN dnf -y install rpm-build desktop-file-utils && dnf clean all

COPY package.sh /usr/local/bin/md-editor-package
WORKDIR /src
CMD ["md-editor-package"]
