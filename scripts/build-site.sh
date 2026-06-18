#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

if ! command -v wasm-bindgen >/dev/null 2>&1; then
  cat >&2 <<'MSG'
error: wasm-bindgen CLI is required to build the static site.
install it with:
  cargo install wasm-bindgen-cli --version 0.2.125
MSG
  exit 1
fi

if ! command -v npm >/dev/null 2>&1; then
  echo "error: npm is required to install local browser vendor assets" >&2
  exit 1
fi

if [ ! -d node_modules/wabt ]; then
  npm install
fi

rm -rf dist
mkdir -p dist/pkg/brainfuck dist/pkg/tinybasic dist/vendor/wabt

cargo build -p brainfuck-wasm --target wasm32-unknown-unknown
cargo build -p tinybasic-wasm --target wasm32-unknown-unknown

wasm-bindgen \
  --target web \
  --out-dir dist/pkg/brainfuck \
  target/wasm32-unknown-unknown/debug/brainfuck_wasm.wasm

wasm-bindgen \
  --target web \
  --out-dir dist/pkg/tinybasic \
  target/wasm32-unknown-unknown/debug/tinybasic_wasm.wasm

cp site/index.html site/styles.css site/app.js dist/
cp node_modules/wabt/index.js dist/vendor/wabt/index.js
find node_modules/wabt -maxdepth 1 -name '*.wasm' -exec cp {} dist/vendor/wabt/ \;

echo "static site built in dist/"
