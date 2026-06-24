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
mkdir -p dist/pkg/adamini dist/pkg/asmmini dist/pkg/brainfuck dist/pkg/cmini dist/pkg/cppmini dist/pkg/fortranmini dist/pkg/gomini dist/pkg/objcmini dist/pkg/pasmini dist/pkg/rustmini dist/pkg/swiftmini dist/pkg/tinybasic dist/vendor/wabt

cargo build -p adamini-wasm --target wasm32-unknown-unknown
cargo build -p asmmini-wasm --target wasm32-unknown-unknown
cargo build -p brainfuck-wasm --target wasm32-unknown-unknown
cargo build -p cmini-wasm --target wasm32-unknown-unknown
cargo build -p cppmini-wasm --target wasm32-unknown-unknown
cargo build -p fortranmini-wasm --target wasm32-unknown-unknown
cargo build -p gomini-wasm --target wasm32-unknown-unknown
cargo build -p objcmini-wasm --target wasm32-unknown-unknown
cargo build -p pasmini-wasm --target wasm32-unknown-unknown
cargo build -p rustmini-wasm --target wasm32-unknown-unknown
cargo build -p swiftmini-wasm --target wasm32-unknown-unknown
cargo build -p tinybasic-wasm --target wasm32-unknown-unknown

wasm-bindgen \
  --target web \
  --out-dir dist/pkg/adamini \
  target/wasm32-unknown-unknown/debug/adamini_wasm.wasm

wasm-bindgen \
  --target web \
  --out-dir dist/pkg/asmmini \
  target/wasm32-unknown-unknown/debug/asmmini_wasm.wasm

wasm-bindgen \
  --target web \
  --out-dir dist/pkg/brainfuck \
  target/wasm32-unknown-unknown/debug/brainfuck_wasm.wasm

wasm-bindgen \
  --target web \
  --out-dir dist/pkg/cmini \
  target/wasm32-unknown-unknown/debug/cmini_wasm.wasm

wasm-bindgen \
  --target web \
  --out-dir dist/pkg/cppmini \
  target/wasm32-unknown-unknown/debug/cppmini_wasm.wasm

wasm-bindgen \
  --target web \
  --out-dir dist/pkg/fortranmini \
  target/wasm32-unknown-unknown/debug/fortranmini_wasm.wasm

wasm-bindgen \
  --target web \
  --out-dir dist/pkg/gomini \
  target/wasm32-unknown-unknown/debug/gomini_wasm.wasm

wasm-bindgen \
  --target web \
  --out-dir dist/pkg/objcmini \
  target/wasm32-unknown-unknown/debug/objcmini_wasm.wasm

wasm-bindgen \
  --target web \
  --out-dir dist/pkg/pasmini \
  target/wasm32-unknown-unknown/debug/pasmini_wasm.wasm

wasm-bindgen \
  --target web \
  --out-dir dist/pkg/rustmini \
  target/wasm32-unknown-unknown/debug/rustmini_wasm.wasm

wasm-bindgen \
  --target web \
  --out-dir dist/pkg/swiftmini \
  target/wasm32-unknown-unknown/debug/swiftmini_wasm.wasm

wasm-bindgen \
  --target web \
  --out-dir dist/pkg/tinybasic \
  target/wasm32-unknown-unknown/debug/tinybasic_wasm.wasm

cp site/index.html site/styles.css site/app.js dist/
touch dist/.nojekyll
cp node_modules/wabt/index.js dist/vendor/wabt/index.js
find node_modules/wabt -maxdepth 1 -name '*.wasm' -exec cp {} dist/vendor/wabt/ \;

echo "static site built in dist/"
