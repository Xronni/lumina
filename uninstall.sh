#!/usr/bin/env bash
set -euo pipefail

rm -f "$HOME/.local/bin/lumina" \
      "$HOME/.local/share/applications/lumina.desktop" \
      "$HOME/.local/share/icons/hicolor/256x256/apps/lumina.png" \
      "$HOME/.local/share/icons/hicolor/512x512/apps/lumina.png"

update-desktop-database "$HOME/.local/share/applications" 2>/dev/null || true
gtk-update-icon-cache -f -t "$HOME/.local/share/icons/hicolor" 2>/dev/null || true

echo "Lumina uninstalled. Your config/history in ~/.config/lumina/ was preserved."
