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
fetch_to "$BASE_URL/test/ken/simpvar.go" "$TMP_DIR/simpvar.go"
fetch_to "$BASE_URL/test/return.go" "$TMP_DIR/return.go"
fetch_to "$BASE_URL/test/codegen/arithmetic.go" "$TMP_DIR/arithmetic.go"
fetch_to "$BASE_URL/test/if.go" "$TMP_DIR/if.go"
fetch_to "$BASE_URL/test/syntax/else.go" "$TMP_DIR/syntax-else.go"
fetch_to "$BASE_URL/test/syntax/if.go" "$TMP_DIR/syntax-if.go"

grep -Fq $'var\tx,y\tint;' "$TMP_DIR/simpvar.go"
grep -Fq "x = x+y;" "$TMP_DIR/simpvar.go"
grep -Fq "a := int64(rand.Uint32())" "$TMP_DIR/divconst.go"
grep -Fq "a = (a << 32) | int64(rand.Uint32())" "$TMP_DIR/divconst.go"
grep -Fq "return a" "$TMP_DIR/divconst.go"
grep -Fq "// return is okay" "$TMP_DIR/return.go"
grep -Fq "b := 40 - a" "$TMP_DIR/arithmetic.go"
grep -Fq "return 15*n + 31*n // 46n" "$TMP_DIR/arithmetic.go"
grep -Fq "Test if statements in various forms." "$TMP_DIR/if.go"
grep -Fq "if true {" "$TMP_DIR/if.go"
grep -Fq "} else {" "$TMP_DIR/if.go"
grep -Fq "count = count + 1" "$TMP_DIR/if.go"
grep -Fq "if true {" "$TMP_DIR/syntax-else.go"
grep -Fq "else ;" "$TMP_DIR/syntax-else.go"
grep -Fq "if {  // ERROR \"missing condition\"" "$TMP_DIR/syntax-if.go"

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

local_cases=(
  $'42\tvalue := 40\n    value = value + 2\n    return value'
  $'35\tvar x int = 15\n    y := 20\n    x = x + y\n    return x'
  $'60\ta := 40\n    return 40 - (20 - a)'
  $'276\tn := 6\n    return 15*n + 31*n'
  $'2\tx := 1\n    x = 2\n    y := x\n    return y'
  $'42\tvalue := 40\n    if value {\n        value = value + 2\n    }\n    return value'
  $'38\tvalue := 40\n    if 0 {\n        value = value + 2\n    } else {\n        value = value - 2\n    }\n    return value'
  $'42\tvalue := 0\n    if 1 {\n        if value + 1 {\n            value = 42\n        }\n    }\n    return value'
)

for case in "${local_cases[@]}"; do
  expected="${case%%	*}"
  body="${case#*	}"
  source="$TMP_DIR/local_${index}.go"
  output="$TMP_DIR/local_${index}"
  cat >"$source" <<SRC
package main

func main() int {
    $body
}
SRC
  (
    cd "$ROOT"
    cargo run -q -p wasmc -- compile go "$source" -o "$output" >/dev/null
  )
  actual="$(node -e "const fs=require('fs'); WebAssembly.instantiate(fs.readFileSync('$output.wasm'), {}).then(({instance})=>console.log(instance.exports.run()))")"
  if [ "$actual" != "$expected" ]; then
    echo "Go local smoke case failed: expected $expected, got $actual for $body" >&2
    exit 1
  fi
  index=$((index + 1))
done

echo "ran BSD-licensed upstream Go divisor smoke cases from golang/go ${GO_COMMIT}, verified upstream variable/assignment/if markers, plus ${#local_cases[@]} local Go smoke cases"
