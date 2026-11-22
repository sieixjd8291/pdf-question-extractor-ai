#!/usr/bin/env bash
set -euo pipefail

export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_INCREMENTAL=0
export CARGO_NET_RETRY=3

if ! command -v cargo >/dev/null 2>&1; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
    | sh -s -- -y --default-toolchain stable --target wasm32-unknown-unknown --profile minimal
fi

# Run xtask in debug profile (it only invokes trunk + tailwindcss), avoiding
# unnecessary release optimization of the build runner itself.
cargo run -p pdf-studio-xtask -- build-web
