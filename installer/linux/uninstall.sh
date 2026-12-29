#!/bin/sh
# Removes what install.sh put in place. Your settings and your pedals stay, in ~/.config/Boreal.
set -eu
case "${LC_ALL:-${LC_MESSAGES:-${LANG:-}}}" in fr*) fr=1 ;; *) fr= ;; esac

data="${XDG_DATA_HOME:-$HOME/.local/share}"
rm -rf "$HOME/.vst3/Boreal.vst3"
rm -f "$HOME/.clap/Boreal.clap" "$HOME/.local/bin/boreal" "$data/applications/boreal.desktop"
for size in 48 64 128 256 512; do
  rm -f "$data/icons/hicolor/${size}x$size/apps/boreal.png"
done
if [ "$fr" ]; then
  echo "Boréal est désinstallé. Tes réglages et tes pédales sont restés dans ~/.config/Boreal."
else
  echo "Boréal is uninstalled. Your settings and your pedals are still in ~/.config/Boreal."
fi
