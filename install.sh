#!/usr/bin/env bash
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN_DIR="${XDG_BIN_HOME:-$HOME/.local/bin}"
APP_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
ICON_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/scalable/apps"

DEV_SYMLINK=0
SKIP_BUILD=0

for arg in "$@"; do
    case "$arg" in
        --dev)      DEV_SYMLINK=1 ;;
        --no-build) SKIP_BUILD=1 ;;
        -h|--help)
            cat <<'EOF'
Usage: ./install.sh [OPTIONS]

Installs steam-rust into your XDG user directories (~/.local/bin, desktop entry, SVG icon)
so it appears immediately in Rofi, Fuzzel, Walker, and Linux desktop launchers.

Options:
  --dev       Symlink ~/.local/bin/steam-rust -> target/release/steam-rust
              (every `cargo build --release` updates your launcher automatically)
  --no-build  Skip `cargo build --release` (use existing target/release/steam-rust)
  -h, --help  Show this help
EOF
            exit 0
            ;;
        *)
            echo "Unknown option: $arg (use --help)" >&2
            exit 1
            ;;
    esac
done

if [[ "$SKIP_BUILD" -eq 0 ]]; then
    echo "==> Building steam-rust (release)..."
    cargo build --release --manifest-path "$REPO_DIR/Cargo.toml"
fi

BIN_SRC="$REPO_DIR/target/release/steam-rust"
if [[ ! -x "$BIN_SRC" ]]; then
    echo "Error: Release binary not found at $BIN_SRC (run without --no-build)." >&2
    exit 1
fi

mkdir -p "$BIN_DIR" "$APP_DIR" "$ICON_DIR"

if [[ "$DEV_SYMLINK" -eq 1 ]]; then
    ln -sf "$BIN_SRC" "$BIN_DIR/steam-rust"
    echo "==> Symlinked $BIN_DIR/steam-rust -> $BIN_SRC"
else
    install -Dm755 "$BIN_SRC" "$BIN_DIR/steam-rust"
    echo "==> Installed binary to $BIN_DIR/steam-rust"
fi

install -Dm644 "$REPO_DIR/assets/steam-rust.svg" "$ICON_DIR/steam-rust.svg"
sed "s|^Exec=.*|Exec=$BIN_DIR/steam-rust|" "$REPO_DIR/assets/steam-rust.desktop" > "$APP_DIR/steam-rust.desktop"
chmod 644 "$APP_DIR/steam-rust.desktop"

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$APP_DIR" 2>/dev/null || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -f -t "${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor" 2>/dev/null || true
fi

echo "==> Installed desktop entry: $APP_DIR/steam-rust.desktop"
echo "==> Installed icon:          $ICON_DIR/steam-rust.svg"
echo "Done! Launch 'Steam Rust' from Rofi (drun) or run 'steam-rust'."
