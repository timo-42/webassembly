#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
GO_COMMIT="${GO_COMMIT:-6d1bcd100967062e45b4f0df2daebcf6df7a02d4}"
BASE_URL="https://raw.githubusercontent.com/golang/go/${GO_COMMIT}"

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
require_cmd awk
require_cmd curl
require_cmd grep
require_cmd node
require_cmd sed
require_cmd mktemp

TMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/wasmc-upstream-go-smoke.XXXXXX")"
trap 'rm -rf "$TMP_DIR"' EXIT

fetch_to "$BASE_URL/LICENSE" "$TMP_DIR/LICENSE"
if ! grep -q "Redistribution and use in source and binary forms" "$TMP_DIR/LICENSE" ||
   ! grep -q "Neither the name of Google LLC nor the names of its" "$TMP_DIR/LICENSE"; then
  echo "license check failed for golang/go ${GO_COMMIT}: expected BSD-style license markers" >&2
  exit 1
fi

fetch_to "$BASE_URL/test/ken/divconst.go" "$TMP_DIR/divconst.go"
if ! grep -q "Test integer division by constants" "$TMP_DIR/divconst.go"; then
  echo "unexpected upstream Go test content in test/ken/divconst.go" >&2
  exit 1
fi

(
  cd "$ROOT"
  cargo build -p wasmc >/dev/null
)

mapfile -t DIVISORS < <(
  grep -oE 'b = a / -?[0-9]+' "$TMP_DIR/divconst.go" |
    sed -E 's/.*\/ (-?[0-9]+)/\1/' |
    awk '!seen[$0]++' |
    head -n 12
)

if [ "${#DIVISORS[@]}" -eq 0 ]; then
  echo "no compatible upstream Go divisor cases found" >&2
  exit 1
fi

index=0
for divisor in "${DIVISORS[@]}"; do
  for numerator in 840 -840; do
    expected="$((numerator / divisor))"
    source="$TMP_DIR/case_${index}.go"
    output="$TMP_DIR/case_${index}"
    cat >"$source" <<SRC
package main

func main() int {
    return $numerator / $divisor
}
SRC
    (
      cd "$ROOT"
      cargo run -q -p wasmc -- compile go "$source" -o "$output" >/dev/null
    )
    actual="$(node -e "const fs=require('fs'); WebAssembly.instantiate(fs.readFileSync('$output.wasm'), {}).then(({instance})=>console.log(instance.exports.run()))")"
    if [ "$actual" != "$expected" ]; then
      echo "upstream Go smoke case failed: expected $expected, got $actual for $numerator / $divisor" >&2
      exit 1
    fi
    index=$((index + 1))
  done
done

echo "ran ${index} BSD-licensed upstream Go divisor smoke cases from golang/go ${GO_COMMIT}"
