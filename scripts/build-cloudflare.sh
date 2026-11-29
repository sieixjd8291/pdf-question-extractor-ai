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

oversized_asset=$(find dist -type f -size +26214400c -print -quit)
if [[ -n "$oversized_asset" ]]; then
  printf 'Cloudflare has a 25 MiB limit per static asset; too large: %s\n' "$oversized_asset" >&2
  exit 1
fi

install -m 0644 workers/_headers dist/_headers
