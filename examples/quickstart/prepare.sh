#!/bin/sh
set -eu

os=$(uname -s)
case "$os" in
    Linux) os=linux ;;
    Darwin) os=macos ;;
    *) echo "This script supports Linux and macOS; use prepare.ps1 on Windows." >&2; exit 1 ;;
esac

arch=$(uname -m)
case "$arch" in
    x86_64|amd64) arch=x86_64 ;;
    aarch64|arm64) arch=aarch64 ;;
    *) echo "Unsupported CPU architecture: $arch" >&2; exit 1 ;;
esac

package="registry/$os-$arch/hello/1.0.0"
mkdir -p "$package/bin"
: > "$package/deps.txt"
rustc "$(dirname "$0")/hello.rs" -o "$package/bin/hello"
printf 'Created local hello package for %s-%s.\n' "$os" "$arch"
