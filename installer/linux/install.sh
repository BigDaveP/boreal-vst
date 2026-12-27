#!/bin/sh
# Installs Boréal for the person who runs it, in their home folder: no administrator rights.
# Running a newer version's install.sh replaces the old one.
set -eu
cd "$(dirname "$0")"

case "${LC_ALL:-${LC_MESSAGES:-${LANG:-}}}" in fr*) fr=1 ;; *) fr= ;; esac
say() { if [ "$fr" ]; then echo "$2"; else echo "$1"; fi; }

if [ "$(id -u)" = 0 ] && [ -z "${BOREAL_ALLOW_ROOT:-}" ]; then
  say "Run this without sudo: Boréal goes in your home folder." \
      "Lance ce script sans sudo : Boréal s'installe dans ton dossier personnel." >&2
  exit 1
fi
if [ "$(uname -m)" != x86_64 ]; then
  say "This version is for 64-bit Intel and AMD processors (x86_64), not $(uname -m)." \
      "Cette version est pour les processeurs Intel et AMD de 64 bits (x86_64), pas $(uname -m)." >&2
  exit 1
fi

data="${XDG_DATA_HOME:-$HOME/.local/share}"
bin="$HOME/.local/bin"

# Each file is removed before it is written again: a DAW that has the old one open keeps it.
mkdir -p "$HOME/.vst3" "$HOME/.clap" "$bin" "$data/applications"
rm -rf "$HOME/.vst3/Boreal.vst3"
cp -r Boreal.vst3 "$HOME/.vst3/"
rm -f "$HOME/.clap/Boreal.clap" "$bin/boreal"
cp Boreal.clap "$HOME/.clap/"
cp boreal "$bin/boreal"
chmod 755 "$bin/boreal"
for size in 48 64 128 256 512; do
  dir="$data/icons/hicolor/${size}x$size/apps"
  mkdir -p "$dir"
  cp "icons/$size.png" "$dir/boreal.png"
done
# The full path: ~/.local/bin is not always where the desktop looks. Read line by line, not with
# sed, since the path may hold any character.
while IFS= read -r line; do
  case "$line" in
    Exec=*) printf 'Exec="%s"\n' "$bin/boreal" ;;
    *) printf '%s\n' "$line" ;;
  esac
done < boreal.desktop > "$data/applications/boreal.desktop"
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$data/applications" >/dev/null 2>&1 || true
fi

say "Boréal $(cat VERSION) is installed. Open Boréal from your applications menu, or rescan the plugins in your DAW." \
    "Boréal $(cat VERSION) est installé. Ouvre Boréal dans le menu des applications, ou relance la recherche de plugins dans ton logiciel de musique."

missing="$(ldd "$bin/boreal" 2>/dev/null | sed -n 's/^[[:space:]]*\(.*\) => not found.*/\1/p')"
if [ -n "$missing" ]; then
  say "The application still needs these libraries, from your distribution: $missing" \
      "Il manque ces bibliothèques à l'application, à installer avec ta distribution : $missing"
fi
if [ -e /usr/lib/vst3/Boreal.vst3 ]; then
  say "Boréal is also installed from the .deb package: remove one of the two (sudo apt remove boreal), or your DAW may show it twice." \
      "Boréal est aussi installé par le paquet .deb : enlève l'un des deux (sudo apt remove boreal), sinon ton logiciel pourrait l'afficher deux fois."
fi
