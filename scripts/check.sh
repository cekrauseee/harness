#!/bin/sh
set -eu
cd "$(dirname "$0")/.."

if ! command -v cargo >/dev/null 2>&1 && command -v rustup >/dev/null 2>&1; then
  compiler=$(rustup which rustc)
  PATH=$(dirname "$compiler"):$PATH
  export PATH
fi

cargo fmt --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-features
cargo run --quiet --locked --bin harness -- --json doctor
git diff --check HEAD
