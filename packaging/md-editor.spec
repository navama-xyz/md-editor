# Packages a binary that is already built (dockerfiles/build.Dockerfile);
# nothing is compiled here. Built by dockerfiles/package.sh, which defines:
#   app_version  the version from Cargo.toml
#   src_dir      the repository root

# The binary is built and stripped by cargo: no debuginfo package, and
# rpmbuild must not strip or post-process it again.
%global debug_package %{nil}
%global __os_install_post %{nil}
%global _build_id_links none

Name:           md-editor
Version:        %{app_version}
Release:        1
Summary:        Lightweight Markdown editor with live preview
# The app is MIT. Bundled: Inter font (OFL-1.1), Hack font (MIT and
# Bitstream-Vera), en_US Hunspell dictionary from SCOWL (as Fedora's
# hunspell-en-US).
License:        MIT AND OFL-1.1 AND Bitstream-Vera AND LGPL-2.1-or-later AND LGPL-2.1-only AND BSD-3-Clause-Modification
URL:            https://github.com/navama-xyz/md-editor
ExclusiveArch:  x86_64

# Loaded at run time (dlopen), so rpm cannot find them by itself.
# Wayland and X11 windows, keyboard layouts and OpenGL (EGL):
Requires:       libEGL.so.1()(64bit)
Requires:       libwayland-client.so.0()(64bit)
Requires:       libwayland-cursor.so.0()(64bit)
Requires:       libwayland-egl.so.1()(64bit)
Requires:       libxkbcommon.so.0()(64bit)
Requires:       libxkbcommon-x11.so.0()(64bit)
Requires:       libX11.so.6()(64bit)
Requires:       libX11-xcb.so.1()(64bit)
Requires:       libXcursor.so.1()(64bit)
Requires:       libXi.so.6()(64bit)
Requires:       libXrandr.so.2()(64bit)
# The OpenGL drivers behind libEGL:
Requires:       mesa-dri-drivers
Requires:       mesa-libEGL
# Programs the app runs: fc-list/fc-match (font list), xdg-open (web links).
Requires:       fontconfig
Requires:       xdg-utils
# Open File/Folder dialogs go through the desktop's portal.
Recommends:     xdg-desktop-portal
# More spell-check languages (en_US is built in).
Suggests:       hunspell-en

%description
md-editor is a lightweight, minimal Markdown editor for Linux with a live
preview, a folder sidebar, an outline, find and replace, spell check and
DOCX export.

%install
install -Dm 0755 %{src_dir}/dist/md-editor %{buildroot}%{_bindir}/md-editor
install -Dm 0644 %{src_dir}/packaging/md-editor.desktop \
    %{buildroot}%{_datadir}/applications/md-editor.desktop
for size in 16 24 32 48 64 128 256 512; do
    install -Dm 0644 %{src_dir}/design/icon/md-editor-$size.png \
        %{buildroot}%{_datadir}/icons/hicolor/${size}x${size}/apps/md-editor.png
done
install -Dm 0644 %{src_dir}/design/icon/md-editor.svg \
    %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/md-editor.svg
install -Dm 0644 -t %{buildroot}%{_licensedir}/md-editor \
    %{src_dir}/LICENSE \
    %{src_dir}/assets/fonts/Inter-LICENSE.txt \
    %{src_dir}/assets/fonts/Hack-LICENSE.md \
    %{src_dir}/assets/dictionaries/LICENSE-en_US.txt
install -Dm 0644 %{src_dir}/README.md %{buildroot}%{_docdir}/md-editor/README.md

%files
%{_bindir}/md-editor
%{_datadir}/applications/md-editor.desktop
%{_datadir}/icons/hicolor/*/apps/md-editor.png
%{_datadir}/icons/hicolor/scalable/apps/md-editor.svg
%{_licensedir}/md-editor/
%{_docdir}/md-editor/
