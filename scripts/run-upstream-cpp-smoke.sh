#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CHIBICC_COMMIT="${CHIBICC_COMMIT:-90d1f7f199cc55b13c7fdb5839d1409806633fdb}"
BASE_URL="https://raw.githubusercontent.com/rui314/chibicc/${CHIBICC_COMMIT}"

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
require_cmd sed
require_cmd mktemp

TMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/wasmc-upstream-cpp-smoke.XXXXXX")"
trap 'rm -rf "$TMP_DIR"' EXIT

fetch_to "$BASE_URL/LICENSE" "$TMP_DIR/LICENSE"
if ! grep -q "MIT License" "$TMP_DIR/LICENSE"; then
  echo "license check failed for chibicc ${CHIBICC_COMMIT}: expected MIT License marker" >&2
  exit 1
fi

fetch_to "$BASE_URL/test/arith.c" "$TMP_DIR/arith.c"

(
  cd "$ROOT"
  cargo build -p wasmc >/dev/null
)

mapfile -t CASES < <(
  grep -oE 'ASSERT\([-0-9]+, [0-9+* /()	-]+\)' "$TMP_DIR/arith.c" |
    sed -E 's/ASSERT\(([-0-9]+), (.*)\)/\1	\2/' |
    head -n 8
)

if [ "${#CASES[@]}" -eq 0 ]; then
  echo "no compatible upstream C-compatible C++ arithmetic cases found" >&2
  exit 1
fi

index=0
for case in "${CASES[@]}"; do
  expected="${case%%	*}"
  expr="${case#*	}"
  source="$TMP_DIR/case_${index}.cpp"
  output="$TMP_DIR/case_${index}"
  cat >"$source" <<SRC
int main() {
  // C++ smoke wraps a C-compatible MIT arithmetic case.
  return $expr;
}
SRC
  (
    cd "$ROOT"
    cargo run -q -p wasmc -- compile cpp "$source" -o "$output" >/dev/null
  )
  actual="$(node -e "const fs=require('fs'); WebAssembly.instantiate(fs.readFileSync('$output.wasm'), {}).then(({instance})=>console.log(instance.exports.run()))")"
  if [ "$actual" != "$expected" ]; then
    echo "upstream C-compatible C++ case failed: expected $expected, got $actual for $expr" >&2
    exit 1
  fi
  index=$((index + 1))
done

echo "ran ${#CASES[@]} MIT-licensed upstream C-compatible C++ smoke cases from chibicc ${CHIBICC_COMMIT}"
