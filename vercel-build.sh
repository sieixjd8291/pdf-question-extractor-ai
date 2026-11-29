#!/bin/sh
set -eu

cache_dir="$PWD/node_modules/.cache/rust-build"
export CARGO_HOME="$cache_dir/cargo"
# Keep old ThinLTO artifacts out of the new WebAssembly release build.
export CARGO_TARGET_DIR="$cache_dir/target-v2"
export CARGO_INCREMENTAL=0 CARGO_NET_RETRY=3
export PATH="$CARGO_HOME/bin:$HOME/.cargo/bin:$PATH"

if ! command -v cargo >/dev/null 2>&1; then
    mkdir -p "$CARGO_HOME"
    installer="$CARGO_HOME/rustup-init.sh"
    trap 'rm -f "$installer"' EXIT
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs -o "$installer"
    sh "$installer" -y --default-toolchain stable --target wasm32-unknown-unknown --profile minimal
    rm -f "$installer"
    trap - EXIT
fi

exec cargo run --locked -p pdf-studio-xtask -- build-web
