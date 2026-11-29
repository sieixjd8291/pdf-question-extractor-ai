#!/usr/bin/env bash
set -euo pipefail

export CARGO_INCREMENTAL=0
export CARGO_NET_RETRY=3
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"

if ! command -v cargo >/dev/null 2>&1; then
  rustup_init="${TMPDIR:-/tmp}/rustup-init.sh"
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs -o "$rustup_init"
  sh "$rustup_init" -y --default-toolchain stable --target wasm32-unknown-unknown --profile minimal
  rm -f "$rustup_init"
  source "$HOME/.cargo/env"
fi

if command -v rustup >/dev/null 2>&1; then
  rustup target add wasm32-unknown-unknown
fi

cargo run -p pdf-studio-xtask -- build-web
