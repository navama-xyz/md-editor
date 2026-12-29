#!/bin/sh
# Packages dist/md-editor, which is already built, into
# dist/md-editor-<version>-linux-x86_64.deb. Runs in a Debian container with
# the repository at /src; it needs only dpkg-deb. scripts/build-deb.sh starts
# it. The .rpm's counterpart is md-editor.spec: keep the two in step.
set -eu
cd "$(dirname "$0")/.."

if [ ! -x dist/md-editor ]; then
    echo "dist/md-editor is missing: run scripts/build-deb.sh." >&2
    exit 1
fi

# The version tag given to the build (RD D-047), or Cargo.toml's (D-041).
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

# The oldest glibc the binary runs on, from the binary itself.
glibc=$(grep -ao 'GLIBC_2\.[0-9.]*[0-9]' dist/md-editor | sed 's/GLIBC_//' | sort -uV | tail -n 1)
if [ -z "$glibc" ]; then
    echo "Could not read the glibc version that dist/md-editor needs." >&2
    exit 1
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
root=$work/md-editor
doc=$root/usr/share/doc/md-editor
icons=$root/usr/share/icons/hicolor

install -Dm 0755 dist/md-editor "$root/usr/bin/md-editor"
install -Dm 0644 packaging/md-editor.desktop "$root/usr/share/applications/md-editor.desktop"
for size in 16 24 32 48 64 128 256 512; do
    install -Dm 0644 "design/icon/md-editor-$size.png" "$icons/${size}x${size}/apps/md-editor.png"
done
install -Dm 0644 design/icon/md-editor.svg "$icons/scalable/apps/md-editor.svg"

# Debian keeps the licenses of a package in one file.
mkdir -p "$doc"
{
    echo "md-editor: https://github.com/navama-xyz/md-editor"
    echo
    echo "The app is under the MIT license. It includes the Inter font (OFL-1.1), the"
    echo "Hack font (MIT and Bitstream Vera) and the en_US Hunspell dictionary from SCOWL."
    for license in LICENSE assets/fonts/Inter-LICENSE.txt assets/fonts/Hack-LICENSE.md \
        assets/dictionaries/LICENSE-en_US.txt; do
        printf '\n\n==== %s ====\n\n' "$license"
        cat "$license"
    done
} > "$doc/copyright"
chmod 0644 "$doc/copyright"

mkdir "$root/DEBIAN"
size=$(du -sk --exclude=DEBIAN "$root" | cut -f 1)
# Most libraries are loaded at run time (dlopen), so they are listed by hand:
# Wayland and X11 windows, keyboard layouts and OpenGL (EGL) with its drivers.
# fontconfig lists the fonts, xdg-open opens web links, and the desktop's
# portal shows the Open File and Open Folder windows.
cat > "$root/DEBIAN/control" <<END
Package: md-editor
Version: $version
Architecture: amd64
Maintainer: NAVAMA.xyz
Installed-Size: $size
Section: editors
Priority: optional
Homepage: https://mde.navama.xyz
Depends: libc6 (>= $glibc), libgcc-s1, libegl1, libgl1-mesa-dri, libwayland-client0, libwayland-cursor0, libwayland-egl1, libxkbcommon0, libxkbcommon-x11-0, libx11-6, libx11-xcb1, libxcursor1, libxi6, libxrandr2, fontconfig, xdg-utils
Recommends: xdg-desktop-portal
Suggests: hunspell-en-us
Description: Lightweight Markdown editor with live preview
 md-editor is a lightweight, minimal Markdown editor for Linux with a live
 preview, a folder sidebar, an outline, find and replace, spell check and
 DOCX export.
END
(cd "$root" && find usr -type f -exec md5sum {} + > DEBIAN/md5sums)
chmod 0644 "$root/DEBIAN/control" "$root/DEBIAN/md5sums"
find "$root" -type d -exec chmod 0755 {} +

out=dist/md-editor-$version-linux-x86_64.deb
dpkg-deb --root-owner-group -Zxz --build "$root" "$out"

# Docker runs as root: hand the file back to the user who started it.
if [ -n "${HOST_UID:-}" ]; then
    chown "$HOST_UID:${HOST_GID:-$HOST_UID}" "$out"
fi
