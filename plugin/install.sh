#!/usr/bin/env bash
# Build Hiss & Glory as VST3 + CLAP and install into ~/.vst3 and ~/.clap (Linux).
# (nih-plug's `cargo xtask bundle` treats the app's Cargo.toml as the workspace root, so bundle by hand.)
set -euo pipefail
cd "$(dirname "$0")"
cargo build --release --lib
so=target/release/libhiss_and_glory_plugin.so
vst="$HOME/.vst3/Hiss and Glory.vst3"
rm -rf "$vst"
mkdir -p "$vst/Contents/x86_64-linux" "$HOME/.clap"
cp "$so" "$vst/Contents/x86_64-linux/Hiss and Glory.so"
cp "$so" "$HOME/.clap/Hiss and Glory.clap"
echo "installed: $vst and ~/.clap/Hiss and Glory.clap"
