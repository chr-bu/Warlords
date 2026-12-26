#!/bin/bash
# Builds Warlords for 64-bit Windows from Linux, and packs it as target/Warlords-windows.zip.
# Needs: sudo apt install gcc-mingw-w64-x86-64 zip, and rustup target add x86_64-pc-windows-gnu
set -e
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
# Leave this computer's folder names out of the program.
export RUSTFLAGS="--remap-path-prefix=$HOME/.cargo=cargo --remap-path-prefix=$PWD=warlords"
export CARGO_PROFILE_RELEASE_STRIP=symbols
cargo build --release --target x86_64-pc-windows-gnu
out="${CARGO_TARGET_DIR:-target}"
dir="$out/zip/Warlords"
rm -rf "$out/zip"
mkdir -p "$dir"
cp "$out/x86_64-pc-windows-gnu/release/warlords.exe" "$dir/Warlords.exe"
cp assets/fonts/OFL.txt "$dir/Alegreya font licence.txt"
sed 's/$/\r/' windows/readme.txt > "$dir/Read me.txt"
rm -f "$out/Warlords-windows.zip"
(cd "$out/zip" && zip -qr ../Warlords-windows.zip Warlords)
ls -lh "$out/Warlords-windows.zip"
