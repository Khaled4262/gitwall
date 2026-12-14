#!/usr/bin/env bash
# Build the Windows release and zip it into dist/gitwall-<version>.zip.
# Needs: rustup target x86_64-pc-windows-gnu, mingw-w64, zip.
set -euo pipefail
cd "$(dirname "$0")/.."

version=$(grep -m1 '^version' Cargo.toml | cut -d '"' -f2)
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
# Keep local folder names (home directory, user name) out of the exe.
cargo_home="${CARGO_HOME:-$HOME/.cargo}"
export RUSTFLAGS="--remap-path-prefix=$HOME=~ --remap-path-prefix=$PWD=gitwall --remap-path-prefix=$cargo_home=cargo"
cargo build --release --target x86_64-pc-windows-gnu

loader=$(find "$cargo_home/registry/src" -path '*webview2-com-sys-*/x64/WebView2Loader.dll' | sort | tail -1)
out="dist/gitwall"
rm -rf dist && mkdir -p "$out"
cp target/x86_64-pc-windows-gnu/release/gitwall.exe "$out/gitwall.exe"
cp "$loader" "$out/"
printf '{\n  "events": []\n}\n' > "$out/calendar.json"
cp scripts/release-readme.txt "$out/README.txt"
(cd dist && zip -qr "gitwall-$version.zip" gitwall)
echo "dist/gitwall-$version.zip"
