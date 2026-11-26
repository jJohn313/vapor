#!/bin/sh
# Cap compiler lints on path dependencies (e.g. local ../rune and vendored crates)
# while preserving full diagnostics for steam-rust itself.
rustc="$1"
shift
case "$*" in
    *--crate-name*)
        if [ "${CARGO_PKG_NAME:-}" != "steam-rust" ]; then
            exec "$rustc" --cap-lints=allow "$@"
        fi
        ;;
esac
exec "$rustc" "$@"
