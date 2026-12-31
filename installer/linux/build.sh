#!/usr/bin/env bash
# Builds the Linux installers in target/installer/. The packages open with a double-click or with the
# system's package manager, and install for every user:
#   Boreal-Linux.deb           Ubuntu, Debian, Mint
#   Boreal-Linux.rpm           Fedora, openSUSE
#   Boreal-Linux.pkg.tar.zst   Arch, Manjaro, EndeavourOS, CachyOS
#   Boreal-Linux.tar.gz        any other distribution: ./install.sh, for the person who runs it
#
#   installer/linux/build.sh 0.1.0
#
# Needs target/bundled/Boreal.vst3 and Boreal.clap (cargo xtask bundle boreal-plugin --release) and
# target/bundled/Boreal (cargo build -p boreal-app --release, then copied there). They run on the
# glibc of the machine that built them, or newer: CI builds them on Ubuntu 22.04 (unix-installers.yml).
# Also needs dpkg-deb, rpmbuild (package rpm), bsdtar (libarchive-tools) and zstd.
set -euo pipefail

version="${1:?usage: build.sh x.y.z}"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "Version '$version' is not x.y.z" >&2; exit 1; }
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
bundled="$root/target/bundled"
assets="$root/installer/assets"
out="$root/target/installer"
for required in Boreal.vst3/Contents/x86_64-linux/Boreal.so Boreal.clap Boreal; do
  [ -f "$bundled/$required" ] || { echo "Missing target/bundled/$required" >&2; exit 1; }
done

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
umask 022

# Without the debug information, which is most of the size.
files="$work/files"
mkdir -p "$files" "$out"
cp -r "$bundled/Boreal.vst3" "$bundled/Boreal.clap" "$bundled/Boreal" "$files/"
mv "$files/Boreal" "$files/boreal"
strip --strip-unneeded "$files/Boreal.vst3/Contents/x86_64-linux/Boreal.so" "$files/Boreal.clap" "$files/boreal"

# The oldest glibc that has everything the three files ask for.
glibc="$(objdump -T "$files/Boreal.vst3/Contents/x86_64-linux/Boreal.so" "$files/Boreal.clap" "$files/boreal" |
  grep -o 'GLIBC_[0-9.]*' | sort -Vu | tail -1 | cut -d_ -f2)"

# What the three packages install.
summary="guitar amps, pedals and a cabinet"
homepage="https://github.com/BigDaveP/boreal-vst"
tree="$work/tree"
install -Dm755 "$files/boreal" "$tree/usr/bin/boreal"
mkdir -p "$tree/usr/lib/vst3" "$tree/usr/lib/clap"
cp -r "$files/Boreal.vst3" "$tree/usr/lib/vst3/"
cp "$files/Boreal.clap" "$tree/usr/lib/clap/"
install -Dm644 "$here/boreal.desktop" "$tree/usr/share/applications/boreal.desktop"
for size in 48 64 128 256 512; do
  install -Dm644 "$assets/icon-$size.png" "$tree/usr/share/icons/hicolor/${size}x$size/apps/boreal.png"
done
find "$tree" -type d -exec chmod 755 {} +
find "$tree/usr/lib" "$tree/usr/share" -type f -exec chmod 644 {} +

# In every package: the sound library is linked, but the window opens the others itself (dlopen), so
# nothing in the files names them.

# --- The .deb
deb="$work/deb"
mkdir -p "$deb/DEBIAN" "$deb/usr/share/doc/boreal"
cp -a "$tree/." "$deb/"
cat > "$deb/usr/share/doc/boreal/copyright" <<EOF
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: Boréal
Source: $homepage

Files: *
Copyright: 2026 BigDaveP
License: GPL-3+
 On Debian systems, the full text is in /usr/share/common-licenses/GPL-3.
EOF
cat > "$deb/DEBIAN/control" <<EOF
Package: boreal
Version: $version
Architecture: amd64
Maintainer: BigDaveP <90649552+BigDaveP@users.noreply.github.com>
Installed-Size: $(du -sk --exclude=DEBIAN "$deb" | cut -f1)
Depends: libc6 (>= $glibc), libgcc-s1, libasound2 | libasound2t64, libx11-6, libx11-xcb1, libxcb1, libxcursor1, libgl1
Recommends: xdg-utils
Section: sound
Priority: optional
Homepage: $homepage
Description: $summary
 Boréal is an open-source guitar rig: amps, pedals, a cabinet with a
 microphone, and L'atelier, a workshop to build your own pedals.
 .
 This package installs the application, which plays without any other
 software, and the VST3 and CLAP plugins for your DAW.
EOF
# xz: the dpkg of older Debians does not read zstd.
dpkg-deb --root-owner-group -Zxz --build "$deb" "$out/Boreal-Linux.deb"

# --- The .rpm. Fedora and openSUSE name their packages differently, so it asks for the libraries
# themselves, which both know.
cat > "$work/boreal.spec" <<EOF
%global debug_package %{nil}
%global __os_install_post %{nil}
%global _build_id_links none
%global _binary_payload w6.xzdio
Name: boreal
Version: $version
Release: 1
Summary: ${summary^}
License: GPL-3.0-or-later
URL: $homepage
AutoReqProv: no
Requires: libc.so.6(GLIBC_$glibc)(64bit)
Requires: libgcc_s.so.1()(64bit)
Requires: libasound.so.2()(64bit)
Requires: libX11.so.6()(64bit)
Requires: libX11-xcb.so.1()(64bit)
Requires: libxcb.so.1()(64bit)
Requires: libXcursor.so.1()(64bit)
Requires: libGL.so.1()(64bit)
Requires: hicolor-icon-theme
Recommends: xdg-utils
%description
Boréal is an open-source guitar rig: amps, pedals, a cabinet with a
microphone, and L'atelier, a workshop to build your own pedals.

This package installs the application, which plays without any other
software, and the VST3 and CLAP plugins for your DAW.
%install
cp -a "$tree/." "%{buildroot}/"
install -Dm644 "$root/LICENSE" "%{buildroot}/usr/share/licenses/boreal/LICENSE"
%files
%defattr(-,root,root)
/usr/bin/boreal
/usr/lib/vst3/Boreal.vst3
/usr/lib/clap/Boreal.clap
/usr/share/applications/boreal.desktop
/usr/share/icons/hicolor/*/apps/boreal.png
%dir /usr/share/licenses/boreal
%license /usr/share/licenses/boreal/LICENSE
EOF
rpmbuild -bb --quiet --target x86_64 --define "_topdir $work/rpm" "$work/boreal.spec"
cp "$work/rpm/RPMS/x86_64/boreal-$version-1.x86_64.rpm" "$out/Boreal-Linux.rpm"

# --- The Arch package: what makepkg writes, a description and a list of the files before them.
arch="$work/arch"
mkdir -p "$arch"
cp -a "$tree/." "$arch/"
install -Dm644 "$root/LICENSE" "$arch/usr/share/licenses/boreal/LICENSE"
cat > "$arch/.PKGINFO" <<EOF
pkgname = boreal
pkgbase = boreal
pkgver = $version-1
pkgdesc = ${summary^}
url = $homepage
builddate = $(date +%s)
packager = BigDaveP <90649552+BigDaveP@users.noreply.github.com>
size = $(du -sb "$arch/usr" | cut -f1)
arch = x86_64
license = GPL-3.0-or-later
depend = glibc>=$glibc
depend = gcc-libs
depend = alsa-lib
depend = libx11
depend = libxcb
depend = libxcursor
depend = libglvnd
depend = hicolor-icon-theme
optdepend = xdg-utils: open the website from the window
EOF
(
  cd "$arch"
  LANG=C bsdtar -czf .MTREE --format=mtree --uid 0 --gid 0 \
    --options='!all,use-set,type,uid,gid,mode,time,size,md5,sha256,link' .PKGINFO usr
  LANG=C bsdtar -cf - --format=gnutar --uid 0 --gid 0 --uname root --gname root .PKGINFO .MTREE usr
) | zstd -q -T0 -19 -f -o "$out/Boreal-Linux.pkg.tar.zst"

# --- The archive
tar="$work/Boreal"
mkdir -p "$tar/icons"
cp -r "$files/." "$tar/"
cp "$here/install.sh" "$here/uninstall.sh" "$here/README.txt" "$here/boreal.desktop" "$root/LICENSE" "$tar/"
for size in 48 64 128 256 512; do cp "$assets/icon-$size.png" "$tar/icons/$size.png"; done
echo "$version" > "$tar/VERSION"
chmod 755 "$tar/install.sh" "$tar/uninstall.sh"
tar -C "$work" --owner=0 --group=0 --numeric-owner -czf "$out/Boreal-Linux.tar.gz" Boreal

echo "Built for glibc $glibc and newer:"
ls -lh "$out"/Boreal-Linux.*
