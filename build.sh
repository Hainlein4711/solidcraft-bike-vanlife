#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
CLI="${SOLIDCRAFT_CLI:-solidcraft-cli}"
(cd crate && cargo test --quiet && cargo build --release --target wasm32-unknown-unknown)
wasm-tools component new crate/target/wasm32-unknown-unknown/release/bike_vanlife.wasm -o bike-vanlife/bike-vanlife.wasm
"$CLI" plugin check bike-vanlife
"$CLI" plugin test bike-vanlife --require-cases
SOLIDCRAFT_CLI="$CLI" node scripts/check-reuse.mjs bike-vanlife
rm -f bike-vanlife.zip
(cd bike-vanlife && zip -rq ../bike-vanlife.zip plugin.json bike-vanlife.wasm icons)
echo "done: bike-vanlife.zip"