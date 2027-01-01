#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN_SRC=""

if [[ -x "$SCRIPT_DIR/lumina" ]]; then
    BIN_SRC="$SCRIPT_DIR/lumina"
elif [[ ! -f "$SCRIPT_DIR/Cargo.toml" && -x "$SCRIPT_DIR/target/release/lumina" ]]; then
    BIN_SRC="$SCRIPT_DIR/target/release/lumina"
else
    echo "Building Lumina in release mode..."
    (cd "$SCRIPT_DIR" && cargo build --release)
    BIN_SRC="$SCRIPT_DIR/target/release/lumina"
fi

mkdir -p "$HOME/.local/bin" \
         "$HOME/.local/share/applications" \
         "$HOME/.local/share/icons/hicolor/256x256/apps" \
         "$HOME/.local/share/icons/hicolor/512x512/apps"

install -m 755 "$BIN_SRC" "$HOME/.local/bin/lumina"

if [[ -f "$SCRIPT_DIR/assets/icon-256.png" ]]; then
    install -m 644 "$SCRIPT_DIR/assets/icon-256.png" "$HOME/.local/share/icons/hicolor/256x256/apps/lumina.png"
fi
if [[ -f "$SCRIPT_DIR/assets/icon.png" ]]; then
    install -m 644 "$SCRIPT_DIR/assets/icon.png" "$HOME/.local/share/icons/hicolor/512x512/apps/lumina.png"
fi

cat > "$HOME/.local/share/applications/lumina.desktop" << EOF
[Desktop Entry]
Version=1.0
Type=Application
Name=Lumina
GenericName=Video Player
Comment=Lightweight ad-free video player powered by libmpv and yt-dlp
Exec=$HOME/.local/bin/lumina %U
Icon=$HOME/.local/share/icons/hicolor/256x256/apps/lumina.png
Terminal=false
Categories=AudioVideo;Video;Player;
MimeType=x-scheme-handler/lumina;video/mp4;video/x-matroska;video/webm;video/avi;video/quicktime;video/mpeg;
StartupNotify=true
StartupWMClass=lumina
EOF

chmod +x "$HOME/.local/share/applications/lumina.desktop"
update-desktop-database "$HOME/.local/share/applications" 2>/dev/null || true
gtk-update-icon-cache -f -t "$HOME/.local/share/icons/hicolor" 2>/dev/null || true

if [[ "${1:-}" == "--browser" ]]; then
    python3 "$SCRIPT_DIR/browser/install.py"
    echo "Chromium: chrome://extensions → Developer mode → Load unpacked → $HOME/.local/share/lumina/browser/chromium"
    echo "Firefox 140+: download the signed XPI from https://github.com/Xronni/lumina/releases/latest"
    echo "Open about:addons → Settings → Install Add-on From File. See browser/README.md."
fi

echo "Lumina installed! Run 'lumina' or launch it from your application menu."
