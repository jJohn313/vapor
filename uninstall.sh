#!/usr/bin/env bash
set -euo pipefail

BIN_DIR="${XDG_BIN_HOME:-$HOME/.local/bin}"
APP_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
ICON_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/scalable/apps"

PURGE=0
for arg in "$@"; do
    case "$arg" in
        --purge) PURGE=1 ;;
        -h|--help)
            echo "Usage: ./uninstall.sh [--purge]"
            echo "  --purge  Also remove ~/.config/vapor and ~/.cache/vapor"
            exit 0
            ;;
        *)
            echo "Unknown option: $arg" >&2
            exit 1
            ;;
    esac
done

rm -f "$BIN_DIR/vapor" "$APP_DIR/vapor.desktop" "$ICON_DIR/vapor.svg"
rm -f "$BIN_DIR/steam-rust" "$APP_DIR/steam-rust.desktop" "$ICON_DIR/steam-rust.svg"

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$APP_DIR" 2>/dev/null || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -f -t "${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor" 2>/dev/null || true
fi

if [[ "$PURGE" -eq 1 ]]; then
    rm -rf "${XDG_CONFIG_HOME:-$HOME/.config}/vapor" "${XDG_CACHE_HOME:-$HOME/.cache}/vapor"
    echo "==> Purged config and cache directories."
fi

echo "==> Uninstalled vapor from $BIN_DIR and XDG desktop entries."
