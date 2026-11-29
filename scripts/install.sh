#!/bin/sh
# Local source install without sudo.
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
destination="$HOME/.local"
if [ "$#" -gt 1 ]; then printf 'Usage: %s [destination]\n' "$0" >&2; exit 2; fi
if [ "$#" -gt 0 ]; then destination=$1; fi
command -v cargo >/dev/null 2>&1 || { echo "Install stable Rust/Cargo first." >&2; exit 1; }
cargo install --locked --path "$root" --root "$destination"
printf 'Installed in %s/bin. Add this directory to PATH if needed.\n' "$destination"
