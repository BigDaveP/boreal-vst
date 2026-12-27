#!/usr/bin/env bash
# Installs and opens Boréal on a Mac made for it (a CI runner: it changes the system, with sudo).
#
#   installer/macos/test-install.sh 0.1.0
#
# Needs target/installer/Boreal-Mac.pkg (build.sh).
set -euo pipefail

version="${1:?usage: test-install.sh x.y.z}"
here="$(cd "$(dirname "$0")" && pwd)"
pkg="$here/../../target/installer/Boreal-Mac.pkg"
app=/Applications/Boreal.app
vst3=/Library/Audio/Plug-Ins/VST3/Boreal.vst3
clap=/Library/Audio/Plug-Ins/CLAP/Boreal.clap
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

check() { if "${@:2}"; then echo "  ok: $1"; else echo "FAILED: $1" >&2; exit 1; fi; }
gone() { [ ! -e "$1" ]; }
field() { /usr/libexec/PlistBuddy -c "Print :$2" "$1/Contents/Info.plist"; }
clean() {
  sudo rm -rf "$app" "$vst3" "$clap"
  for part in app vst3 clap; do sudo pkgutil --forget "io.github.bigdavep.boreal.$part.pkg" >/dev/null 2>&1 || true; done
}
loads() { python3 - "$@" <<'PY'
import ctypes, sys
path, symbol = sys.argv[1:]
getattr(ctypes.CDLL(path), symbol)
PY
}
# Whether the machine draws with a graphics processor, as every Mac does and GitHub's do not.
has_graphics() {
  cat > "$work/graphics.swift" <<'SWIFT'
import AppKit
let wanted = [NSOpenGLPFAOpenGLProfile, NSOpenGLProfileVersion3_2Core, NSOpenGLPFAAccelerated, 0]
exit(NSOpenGLPixelFormat(attributes: wanted.map { UInt32($0) }) == nil ? 1 : 0)
SWIFT
  swiftc -suppress-warnings "$work/graphics.swift" -o "$work/graphics" || { echo "FAILED: graphics.swift" >&2; exit 1; }
  "$work/graphics"
}

# Waits for a window of the application, on the screen and of a real size: a process that is still
# there proves nothing, since it can be about to stop.
cat > "$work/window.swift" <<'SWIFT'
import AppKit
for _ in 0..<40 {
  let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
  for w in all where (w[kCGWindowOwnerName as String] as? String ?? "").hasPrefix("Bor") {
    let b = w[kCGWindowBounds as String] as? [String: Double] ?? [:]
    if (b["Width"] ?? 0) > 600 && (b["Height"] ?? 0) > 400 {
      print("  window: \(b["Width"]!) x \(b["Height"]!)")
      exit(0)
    }
  }
  usleep(500_000)
}
exit(1)
SWIFT

opens() {
  local pid=
  if has_graphics; then
    open "$app" # as the Finder does
  else
    echo "  (no graphics processor here: the window is drawn in software)"
    clang -dynamiclib -arch arm64 -arch x86_64 -Wno-deprecated-declarations -framework AppKit \
      -o "$work/software-gl.dylib" "$here/software-gl.m" || return 1
    DYLD_INSERT_LIBRARIES="$work/software-gl.dylib" "$app/Contents/MacOS/Boreal" 2> "$work/said" &
  fi
  swiftc -suppress-warnings "$work/window.swift" -o "$work/window" || return 1
  if "$work/window" && sleep 5 && pid="$(pgrep -f "$app/Contents/MacOS/Boreal")"; then
    kill $pid
    return 0
  fi
  cat "$work/said" >&2 2>/dev/null || true
  find ~/Library/Logs/DiagnosticReports -name 'Boreal*' -exec head -c 6000 {} + >&2 2>/dev/null || true
  pkill -f "$app/Contents/MacOS/Boreal" || true
  return 1
}

for path in "$app" "$vst3" "$clap"; do check "not there yet: $path" gone "$path"; done

echo "== everything"
sudo installer -pkg "$pkg" -target /
for bundle in "$app" "$vst3" "$clap"; do
  check "installed: $bundle" test -x "$bundle/Contents/MacOS/Boreal"
  check "  version $version" test "$(field "$bundle" CFBundleShortVersionString)" = "$version"
  check "  its signature holds" codesign --verify --strict "$bundle"
  check "  for both processors" lipo "$bundle/Contents/MacOS/Boreal" -verify_arch arm64 x86_64
done
check "the VST3 loads" loads "$vst3/Contents/MacOS/Boreal" GetPluginFactory
check "the CLAP loads" loads "$clap/Contents/MacOS/Boreal" clap_entry
check "macOS can ask for the microphone" test -n "$(field "$app" NSMicrophoneUsageDescription)"
check "the application opens its window, and stays" opens

echo "== again, over a damaged copy that was moved"
sudo mv "$app" /Applications/Moved.app
sudo rm "$vst3/Contents/MacOS/Boreal"
sudo installer -pkg "$pkg" -target /
check "the application is back in its folder" test -x "$app/Contents/MacOS/Boreal"
check "the VST3 is whole again" codesign --verify --strict "$vst3"
sudo rm -rf /Applications/Moved.app
clean

echo "== the VST3 alone"
installer -pkg "$pkg" -target / -showChoiceChangesXML > "$work/choices.plist"
python3 - "$work/choices.plist" <<'PY'
import plistlib, sys
with open(sys.argv[1], "rb") as f:
    choices = plistlib.load(f)
seen = {c["choiceIdentifier"] for c in choices}
assert {"app", "vst3", "clap"} <= seen, seen
for c in choices:
    if c["choiceAttribute"] == "selected" and c["choiceIdentifier"] in ("app", "clap"):
        c["attributeSetting"] = 0
with open(sys.argv[1], "wb") as f:
    plistlib.dump(choices, f)
PY
sudo installer -pkg "$pkg" -target / -applyChoiceChangesXML "$work/choices.plist"
check "the VST3 is there" test -d "$vst3"
check "the CLAP is not" gone "$clap"
check "the application is not" gone "$app"
clean
echo "The package installs, opens and installs again."
