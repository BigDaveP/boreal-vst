#!/usr/bin/env bash
# Builds the macOS installer: target/installer/Boreal-Mac.pkg, for Apple Silicon and Intel.
#
#   installer/macos/build.sh 0.1.0
#
# Needs, in target/bundled/ and for both processors: Boreal.vst3 and Boreal.clap (cargo xtask
# bundle-universal boreal-plugin --release), and Boreal, the application's executable (see
# .github/workflows/unix-installers.yml). Runs on macOS only.
#
# Nothing is signed by Apple: the code gets an "ad hoc" signature, without which Apple Silicon does
# not run it, and macOS warns when the installer is opened.
set -euo pipefail

version="${1:?usage: build.sh x.y.z}"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "Version '$version' is not x.y.z" >&2; exit 1; }
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
bundled="$root/target/bundled"
out="$root/target/installer"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$out" "$work/packages"

# One folder for each part, laid out as it will be on the disk.
app="$work/app/Boreal.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$work/vst3" "$work/clap"
cp "$bundled/Boreal" "$app/Contents/MacOS/Boreal"
chmod 755 "$app/Contents/MacOS/Boreal"
cp "$here/Info.plist" "$app/Contents/Info.plist"
cp "$root/installer/assets/boreal.icns" "$app/Contents/Resources/boreal.icns"
cp "$root/LICENSE" "$app/Contents/Resources/LICENSE"
cp -R "$bundled/Boreal.vst3" "$work/vst3/"
cp -R "$bundled/Boreal.clap" "$work/clap/"

finish() { # $1 bundle, $2 identifier
  local plist="$1/Contents/Info.plist" binary="$1/Contents/MacOS/Boreal"
  for arch in arm64 x86_64; do
    lipo "$binary" -verify_arch "$arch" || { echo "$binary has no $arch" >&2; exit 1; }
  done
  # The bundler gives both plugins the same identifier and version 1.0.0.
  /usr/libexec/PlistBuddy -c "Set :CFBundleIdentifier $2" \
    -c "Set :CFBundleShortVersionString $version" -c "Set :CFBundleVersion $version" "$plist"
  plutil -lint "$plist"
  strip -Sx "$binary"
  codesign --force --sign - "$1" # last: it seals everything above
  codesign --verify --strict "$1"
}
finish "$app" io.github.bigdavep.boreal
finish "$work/vst3/Boreal.vst3" io.github.bigdavep.boreal.vst3
finish "$work/clap/Boreal.clap" io.github.bigdavep.boreal.clap

package() { # $1 part, $2 where it goes
  local components="$work/$1.plist"
  pkgbuild --analyze --root "$work/$1" "$components"
  # Always in its folder, even if the person moved an older copy elsewhere, and always replaced,
  # so that an older version can be put back.
  plutil -replace 0.BundleIsRelocatable -bool NO "$components"
  plutil -replace 0.BundleIsVersionChecked -bool NO "$components"
  pkgbuild --root "$work/$1" --component-plist "$components" --install-location "$2" \
    --identifier "io.github.bigdavep.boreal.$1.pkg" --version "$version" "$work/packages/$1.pkg"
}
package app /Applications
package vst3 /Library/Audio/Plug-Ins/VST3
package clap /Library/Audio/Plug-Ins/CLAP

cp -R "$here/resources" "$work/resources"
cp "$root/LICENSE" "$work/resources/LICENSE.txt"
sed "s/@VERSION@/$version/g" "$here/distribution.xml" > "$work/distribution.xml"
productbuild --distribution "$work/distribution.xml" --package-path "$work/packages" \
  --resources "$work/resources" "$out/Boreal-Mac.pkg"
ls -lh "$out/Boreal-Mac.pkg"
