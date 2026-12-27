#!/usr/bin/env bash
# Every check for Axiom; the first failure stops it. Needs the sibling checkouts (README.md).
set -euo pipefail
cd "$(dirname "$0")/.."
echo "== fmt";    cargo fmt -p axiom -p axiom-web -p axiom-native -p axiom-mcp -- --check
echo "== clippy"; cargo clippy --workspace --all-targets -- -D warnings
echo "== tests";  cargo test --workspace
echo "== wasm";   cargo check -p axiom-web --target wasm32-unknown-unknown
echo "== same";   node scripts/same.mjs
echo "gates: all passed"
