#!/usr/bin/env bash
set -euo pipefail

# Persist Cargo registry, compiled WASM/xtask target artifacts, and CLI tools
# inside `node_modules/.cache/rust-build`, which Vercel automatically caches
# across deployments even when `framework: null`.
CACHE_ROOT="$PWD/node_modules/.cache/rust-build"
CACHE_BIN="$CACHE_ROOT/bin"
export CARGO_HOME="$CACHE_ROOT/cargo"
export CARGO_TARGET_DIR="$CACHE_ROOT/target"
export PATH="$CACHE_BIN:$CARGO_HOME/bin:$HOME/.cargo/bin:$PATH"
export CARGO_INCREMENTAL=0
export CARGO_NET_RETRY=3

mkdir -p "$CACHE_BIN" "$CARGO_HOME" "$CARGO_TARGET_DIR"

if ! command -v cargo >/dev/null 2>&1; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
    | sh -s -- -y --default-toolchain stable --target wasm32-unknown-unknown --profile minimal
fi

# Run xtask in debug profile (it only invokes trunk + tailwindcss), avoiding
# unnecessary release optimization of the build runner itself.
cargo run -p pdf-studio-xtask -- build-web

# Mirror downloaded CLI tools from ~/.cargo/bin into the Vercel-cached bin dir
# so subsequent deployments skip re-downloading wasm-bindgen, trunk, and tailwindcss.
for bin in wasm-bindgen trunk tailwindcss; do
  if [ -x "$HOME/.cargo/bin/$bin" ] && [ ! -x "$CACHE_BIN/$bin" ]; then
    cp -f "$HOME/.cargo/bin/$bin" "$CACHE_BIN/$bin"
  fi
done
