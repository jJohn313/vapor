#!/usr/bin/env bash
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DESTDIR=""
PREFIX=""
DEV_SYMLINK=0
SKIP_BUILD=0

while [[ $# -gt 0 ]]; do
    case "$1" in
        --dev)      DEV_SYMLINK=1; shift ;;
        --no-build) SKIP_BUILD=1; shift ;;
        --destdir)  DESTDIR="${2:?--destdir requires a path}"; shift 2 ;;
        --prefix)   PREFIX="${2:?--prefix requires a path}"; shift 2 ;;
        -h|--help)
            cat <<'EOF'
Usage: ./install.sh [OPTIONS]

Installs vapor into your XDG user directories (~/.local/bin, desktop entry, SVG icon)
or a staged package root (--prefix /usr --destdir "$pkgdir").

Options:
  --dev           Symlink ~/.local/bin/vapor -> target/release/vapor
                  (every `cargo build --release` updates your launcher automatically)
  --no-build      Skip `cargo build --release` (use existing target/release/vapor)
  --prefix <DIR>  Install prefix (default: user XDG ~/.local)
  --destdir <DIR> Stage into DESTDIR for packaging (e.g. AUR PKGBUILD)
  -h, --help      Show this help
EOF
            exit 0
            ;;
        *)
            echo "Unknown option: $1 (use --help)" >&2
            exit 1
            ;;
    esac
done

if [[ -n "$PREFIX" ]]; then
    BIN_DIR="${DESTDIR}${PREFIX}/bin"
    APP_DIR="${DESTDIR}${PREFIX}/share/applications"
    ICON_DIR="${DESTDIR}${PREFIX}/share/icons/hicolor/scalable/apps"
    EXEC_BIN="${PREFIX}/bin/vapor"
else
    BIN_DIR="${DESTDIR}${XDG_BIN_HOME:-$HOME/.local/bin}"
    APP_DIR="${DESTDIR}${XDG_DATA_HOME:-$HOME/.local/share}/applications"
    ICON_DIR="${DESTDIR}${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/scalable/apps"
    EXEC_BIN="${XDG_BIN_HOME:-$HOME/.local/bin}/vapor"
fi

if [[ "$SKIP_BUILD" -eq 0 ]]; then
    echo "==> Building vapor (release)..."
    cargo build --release --locked --manifest-path "$REPO_DIR/Cargo.toml"
fi

TARGET_DIR="${CARGO_TARGET_DIR:-$REPO_DIR/target}"
BIN_SRC="$TARGET_DIR/release/vapor"
if [[ ! -x "$BIN_SRC" ]]; then
    echo "Error: Release binary not found at $BIN_SRC (run without --no-build)." >&2
    exit 1
fi

mkdir -p "$BIN_DIR" "$APP_DIR" "$ICON_DIR"

if [[ -z "$DESTDIR" && -z "$PREFIX" ]]; then
    # Remove legacy steam-rust launcher artifacts so app launchers don't show duplicates
    rm -f "$BIN_DIR/steam-rust" "$APP_DIR/steam-rust.desktop" "$ICON_DIR/steam-rust.svg"
fi

if [[ "$DEV_SYMLINK" -eq 1 ]]; then
    ln -sf "$BIN_SRC" "$BIN_DIR/vapor"
    echo "==> Symlinked $BIN_DIR/vapor -> $BIN_SRC"
else
    install -Dm755 "$BIN_SRC" "$BIN_DIR/vapor"
    echo "==> Installed binary to $BIN_DIR/vapor"
fi

install -Dm644 "$REPO_DIR/assets/vapor.svg" "$ICON_DIR/vapor.svg"
sed "s|^Exec=.*|Exec=$EXEC_BIN|" "$REPO_DIR/assets/vapor.desktop" > "$APP_DIR/vapor.desktop"
chmod 644 "$APP_DIR/vapor.desktop"

if [[ -z "$DESTDIR" ]]; then
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database "$APP_DIR" 2>/dev/null || true
    fi
    if command -v gtk-update-icon-cache >/dev/null 2>&1; then
        gtk-update-icon-cache -f -t "${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor" 2>/dev/null || true
    fi
fi

echo "==> Installed desktop entry: $APP_DIR/vapor.desktop"
echo "==> Installed icon:          $ICON_DIR/vapor.svg"
echo "Done! Launch 'Vapor' from Rofi (drun) or run 'vapor'."
