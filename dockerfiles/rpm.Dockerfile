# Container 2 of 2: packages dist/md-editor (made by build.Dockerfile) into
# dist/md-editor-<version>-linux-x86_64.rpm (RD NFR-06, NFR-07).
#
# Run from the repository root, after the build container
# (scripts/build-rpm.sh does all of this):
#   podman build -t md-editor-rpm -f dockerfiles/rpm.Dockerfile dockerfiles
#   podman run --rm -v "$PWD":/src:z md-editor-rpm

FROM docker.io/library/almalinux:9

RUN dnf -y install rpm-build desktop-file-utils && dnf clean all

COPY package.sh /usr/local/bin/md-editor-package
WORKDIR /src
CMD ["md-editor-package"]
