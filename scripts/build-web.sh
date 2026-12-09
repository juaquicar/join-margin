#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --locked --lib --release --no-default-features --features web --target wasm32-unknown-unknown
wasm-bindgen --target web --no-typescript --out-dir docs/wasm target/wasm32-unknown-unknown/release/join_margin.wasm
