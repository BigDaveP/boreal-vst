#!/usr/bin/env bash
# Builds the two Linux installers in target/installer/:
#   Boreal-Linux.deb      Ubuntu, Debian, Mint: opens with a double-click, for every user
#   Boreal-Linux.tar.gz   any other distribution: ./install.sh, for the person who runs it
#
#   installer/linux/build.sh 0.1.0
#
# Needs target/bundled/Boreal.vst3 and Boreal.clap (cargo xtask bundle boreal-plugin --release) and
# target/bundled/Boreal (cargo build -p boreal-app --release, then copied there). They run on the
# glibc of the machine that built them, or newer: CI builds them on Ubuntu 22.04 (unix-installers.yml).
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

# --- The .deb
deb="$work/deb"
install -Dm755 "$files/boreal" "$deb/usr/bin/boreal"
mkdir -p "$deb/usr/lib/vst3" "$deb/usr/lib/clap" "$deb/DEBIAN"
cp -r "$files/Boreal.vst3" "$deb/usr/lib/vst3/"
install -m644 "$files/Boreal.clap" "$deb/usr/lib/clap/"
install -Dm644 "$here/boreal.desktop" "$deb/usr/share/applications/boreal.desktop"
for size in 48 64 128 256 512; do
  install -Dm644 "$assets/icon-$size.png" "$deb/usr/share/icons/hicolor/${size}x$size/apps/boreal.png"
done
mkdir -p "$deb/usr/share/doc/boreal"
cat > "$deb/usr/share/doc/boreal/copyright" <<EOF
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: Boréal
Source: https://github.com/BigDaveP/boreal-vst

Files: *
Copyright: 2026 BigDaveP
License: GPL-3+
 On Debian systems, the full text is in /usr/share/common-licenses/GPL-3.
EOF
# libasound2 is linked; the window opens the others itself (dlopen), so nothing else names them.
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
Homepage: https://github.com/BigDaveP/boreal-vst
Description: guitar amps, pedals and a cabinet
 Boréal is an open-source guitar rig: amps, pedals, a cabinet with a
 microphone, and L'atelier, a workshop to build your own pedals.
 .
 This package installs the application, which plays without any other
 software, and the VST3 and CLAP plugins for your DAW.
EOF
find "$deb" -type d -exec chmod 755 {} +
find "$deb/usr/lib" "$deb/usr/share" -type f -exec chmod 644 {} +
# xz: the dpkg of older Debians does not read zstd.
dpkg-deb --root-owner-group -Zxz --build "$deb" "$out/Boreal-Linux.deb"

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
ls -lh "$out/Boreal-Linux.deb" "$out/Boreal-Linux.tar.gz"
