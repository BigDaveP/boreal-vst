#!/usr/bin/env bash
# Installs, opens and removes Boréal on a machine made for it (a CI container: it changes the system).
#
#   installer/linux/test-install.sh deb 0.1.0      Boreal-Linux.deb, with apt, as root
#   installer/linux/test-install.sh rpm 0.1.0      Boreal-Linux.rpm, with dnf or zypper, as root
#   installer/linux/test-install.sh arch 0.1.0     Boreal-Linux.pkg.tar.zst, with pacman, as root
#   installer/linux/test-install.sh tar 0.1.0      Boreal-Linux.tar.gz
#
# Needs target/installer/ (build.sh), Xvfb, xwininfo and python3.
set -euo pipefail

kind="${1:?deb, rpm, arch or tar}"
version="${2:?version}"
out="$(cd "$(dirname "$0")/../.." && pwd)/target/installer"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
export HOME="$work/home with spaces" LANG=C.UTF-8
unset XDG_DATA_HOME XDG_CONFIG_HOME LC_ALL LC_MESSAGES
mkdir -p "$HOME/.config/Boreal"
echo 'marker' > "$HOME/.config/Boreal/keep.txt"

check() { if "${@:2}"; then echo "  ok: $1"; else echo "FAILED: $1" >&2; exit 1; fi; }
gone() { [ ! -e "$1" ]; }

opens() { # the application, by its path: its window must come up
  local log="$work/app.log" found= pid xvfb
  Xvfb -displayfd 3 -screen 0 1600x1200x24 3>"$work/display" 2>/dev/null &
  xvfb=$!
  for _ in $(seq 20); do [ -s "$work/display" ] && break; sleep 0.5; done
  local DISPLAY
  DISPLAY=":$(cat "$work/display")"
  export DISPLAY
  "$1" >"$log" 2>&1 &
  pid=$!
  for _ in $(seq 20); do
    sleep 1
    if xwininfo -root -tree 2>/dev/null | grep -q 'Bor.*al"'; then found=1; break; fi
    kill -0 "$pid" 2>/dev/null || break
  done
  kill "$pid" 2>/dev/null || true
  kill "$xvfb" 2>/dev/null || true
  wait "$pid" "$xvfb" 2>/dev/null || true
  [ "$found" ] || { tail -5 "$log" >&2; return 1; }
}

loads() { python3 - "$@" <<'PY'
import ctypes, sys
path, symbol = sys.argv[1:]
getattr(ctypes.CDLL(path), symbol)
PY
}

checks() { # $1 VST3 folder, $2 CLAP folder, $3 application, $4 .desktop, $5 icons
  check "the VST3 loads" loads "$1/Boreal.vst3/Contents/x86_64-linux/Boreal.so" GetPluginFactory
  check "the CLAP loads" loads "$2/Boreal.clap" clap_entry
  check "the application is executable" test -x "$3"
  check "it is in the applications menu" grep -q '^Name=Boréal$' "$4"
  if command -v desktop-file-validate >/dev/null; then
    check "the menu entry is valid" desktop-file-validate "$4"
  fi
  check "its icon is there" test -s "$5/hicolor/256x256/apps/boreal.png"
  check "its window opens" opens "$3"
}

absent() {
  local path
  for path in "$@"; do check "gone: $path" gone "$path"; done
  check "the settings are still there" grep -q marker "$HOME/.config/Boreal/keep.txt"
}

system_checks() {
  checks /usr/lib/vst3 /usr/lib/clap /usr/bin/boreal /usr/share/applications/boreal.desktop /usr/share/icons
}
system_absent() {
  absent /usr/lib/vst3/Boreal.vst3 /usr/lib/clap/Boreal.clap /usr/bin/boreal /usr/share/applications/boreal.desktop
}

case "$kind" in
  deb)
    cp "$out/Boreal-Linux.deb" /tmp/Boreal-Linux.deb # apt's own user reads it from here
    apt-get install -y --no-install-recommends /tmp/Boreal-Linux.deb
    check "version $version" test "$(dpkg-query -W -f '${Version}' boreal)" = "$version"
    system_checks
    apt-get install -y --reinstall /tmp/Boreal-Linux.deb
    apt-get remove -y boreal
    system_absent
    ;;
  rpm)
    # The commands of the manual.
    if command -v dnf >/dev/null; then
      dnf install -y "$out/Boreal-Linux.rpm"
    else
      zypper --non-interactive install --allow-unsigned-rpm "$out/Boreal-Linux.rpm"
    fi
    check "version $version" test "$(rpm -q --qf '%{VERSION}' boreal)" = "$version"
    check "every file is as it was packed" rpm -V boreal
    system_checks
    if command -v dnf >/dev/null; then dnf remove -y boreal; else zypper --non-interactive remove boreal; fi
    system_absent
    ;;
  arch)
    pacman -U --noconfirm "$out/Boreal-Linux.pkg.tar.zst"
    check "version $version" test "$(pacman -Q boreal)" = "boreal $version-1"
    check "every file is as it was packed" pacman -Qkk boreal
    system_checks
    pacman -R --noconfirm boreal
    system_absent
    ;;
  tar)
    tar -C "$work" -xzf "$out/Boreal-Linux.tar.gz"
    check "version $version" grep -qx "$version" "$work/Boreal/VERSION"
    export BOREAL_ALLOW_ROOT=1
    "$work/Boreal/install.sh"
    # A second time over the first, and in French.
    LANG=fr_CA.UTF-8 "$work/Boreal/install.sh" | tee "$work/said"
    check "it speaks French" grep -q 'est installé' "$work/said"
    checks "$HOME/.vst3" "$HOME/.clap" "$HOME/.local/bin/boreal" \
      "$HOME/.local/share/applications/boreal.desktop" "$HOME/.local/share/icons"
    check "the menu opens the installed application" \
      grep -qxF "Exec=\"$HOME/.local/bin/boreal\"" "$HOME/.local/share/applications/boreal.desktop"
    "$work/Boreal/uninstall.sh"
    absent "$HOME/.vst3/Boreal.vst3" "$HOME/.clap/Boreal.clap" "$HOME/.local/bin/boreal" \
      "$HOME/.local/share/applications/boreal.desktop"
    ;;
  *) echo "deb, rpm, arch or tar, not '$kind'" >&2; exit 2 ;;
esac
echo "The $kind installs, opens and uninstalls."
