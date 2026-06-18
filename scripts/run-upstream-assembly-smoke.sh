#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
LEARN_NASM_COMMIT="${LEARN_NASM_COMMIT:-a3dedc7badfd6484ebce81949ab6f7c20b82072b}"
BASE_URL="https://raw.githubusercontent.com/santi224m/learn-nasm/${LEARN_NASM_COMMIT}"

require_cmd() {
  if ! command -v "$1" >/dev/null 2>&1; then
    echo "missing required command: $1" >&2
    exit 1
  fi
}

fetch_to() {
  local url="$1"
  local dest="$2"
  if ! curl -fsSL "$url" -o "$dest"; then
    echo "failed to download $url" >&2
    exit 1
  fi
}

require_cmd cargo
require_cmd curl
require_cmd grep
require_cmd node
require_cmd mktemp

TMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/wasmc-upstream-assembly-smoke.XXXXXX")"
trap 'rm -rf "$TMP_DIR"' EXIT

fetch_to "$BASE_URL/LICENSE" "$TMP_DIR/LICENSE"
if ! grep -q "MIT License" "$TMP_DIR/LICENSE" ||
   ! grep -q "Permission is hereby granted, free of charge" "$TMP_DIR/LICENSE" ||
   ! grep -q "THE SOFTWARE IS PROVIDED \"AS IS\"" "$TMP_DIR/LICENSE"; then
  echo "license check failed for santi224m/learn-nasm ${LEARN_NASM_COMMIT}: expected MIT markers" >&2
  exit 1
fi

fetch_to "$BASE_URL/basic_examples/add/addition.asm" "$TMP_DIR/addition.asm"
fetch_to "$BASE_URL/basic_examples/multiplication/multiplication.asm" "$TMP_DIR/multiplication.asm"
if ! grep -q "global.*_start" "$TMP_DIR/addition.asm" ||
   ! grep -q "add.*r13d, r14d" "$TMP_DIR/addition.asm" ||
   ! grep -q "mov.*rax, 60" "$TMP_DIR/addition.asm" ||
   ! grep -q "global.*_start" "$TMP_DIR/multiplication.asm" ||
   ! grep -q "imul.*r13d, r14d" "$TMP_DIR/multiplication.asm"; then
  echo "unexpected upstream learn-nasm arithmetic source content" >&2
  exit 1
fi

(
  cd "$ROOT"
  cargo build -p wasmc >/dev/null
)

cases=(
  "42	mov eax, 42"
  "47	mov eax, 5|add eax, 6|imul eax, 7|sub eax, 30"
  "-7	mov eax, -3|imul eax, 4|add eax, 5"
)

index=0
for case in "${cases[@]}"; do
  expected="${case%%	*}"
  encoded="${case#*	}"
  source="$TMP_DIR/case_${index}.asm"
  output="$TMP_DIR/case_${index}"
  {
    echo "global main"
    echo "main:"
    IFS='|' read -ra instructions <<<"$encoded"
    for instruction in "${instructions[@]}"; do
      echo "  $instruction"
    done
    echo "  ret"
  } >"$source"
  (
    cd "$ROOT"
    cargo run -q -p wasmc -- compile assembly "$source" -o "$output" >/dev/null
  )
  actual="$(node -e "const fs=require('fs'); WebAssembly.instantiate(fs.readFileSync('$output.wasm'), {}).then(({instance})=>console.log(instance.exports.run()))")"
  if [ "$actual" != "$expected" ]; then
    echo "Assembly smoke case failed: expected $expected, got $actual for $encoded" >&2
    exit 1
  fi
  index=$((index + 1))
done

echo "verified MIT-licensed upstream Assembly arithmetic markers from santi224m/learn-nasm ${LEARN_NASM_COMMIT}; ran ${#cases[@]} local first-slice Assembly smoke cases"
