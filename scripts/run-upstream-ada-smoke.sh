#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ADA_EXAMPLES_COMMIT="${ADA_EXAMPLES_COMMIT:-44ae9e67d60d1eaaffda2b04a87888a781df8857}"
BASE_URL="https://raw.githubusercontent.com/michelou/ada-examples/${ADA_EXAMPLES_COMMIT}/intro-to-ada/Increment"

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

TMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/wasmc-upstream-ada-smoke.XXXXXX")"
trap 'rm -rf "$TMP_DIR"' EXIT

fetch_to "$BASE_URL/Makefile" "$TMP_DIR/Makefile"
if ! grep -q "Licensed under the MIT License" "$TMP_DIR/Makefile"; then
  echo "license check failed for michelou/ada-examples Increment ${ADA_EXAMPLES_COMMIT}: expected MIT marker" >&2
  exit 1
fi

# The repository does not carry a root license file at this pinned ref. Scope
# the check to the Increment example subtree: its Makefile contains the MIT
# marker, builds src/show*.adb from the same directory, and that main source
# imports the Increment_By spec/body downloaded below.
fetch_to "$BASE_URL/src/show_increment.adb" "$TMP_DIR/show_increment.adb"
fetch_to "$BASE_URL/src/increment_by.adb" "$TMP_DIR/increment_by.adb"
fetch_to "$BASE_URL/src/increment_by.ads" "$TMP_DIR/increment_by.ads"
if ! grep -q 'SOURCES = $(wildcard $(SOURCE_DIR)/show\*.adb)' "$TMP_DIR/Makefile" ||
   ! grep -q "with Increment_By;" "$TMP_DIR/show_increment.adb" ||
   ! grep -q "return I + Incr;" "$TMP_DIR/increment_by.adb" ||
   ! grep -q "Default value for parameters" "$TMP_DIR/increment_by.ads"; then
  echo "unexpected upstream Ada Increment example content" >&2
  exit 1
fi

(
  cd "$ROOT"
  cargo build -p wasmc >/dev/null
)

cases=(
  "1	0 + 1"
  "42	41 + 1"
  "-7	-8 + 1"
)

index=0
for case in "${cases[@]}"; do
  expected="${case%%	*}"
  expr="${case#*	}"
  source="$TMP_DIR/case_${index}.adb"
  output="$TMP_DIR/case_${index}"
  cat >"$source" <<SRC
function Main return Integer is
begin
   return $expr;
end Main;
SRC
  (
    cd "$ROOT"
    cargo run -q -p wasmc -- compile ada "$source" -o "$output" >/dev/null
  )
  actual="$(node -e "const fs=require('fs'); WebAssembly.instantiate(fs.readFileSync('$output.wasm'), {}).then(({instance})=>console.log(instance.exports.run()))")"
  if [ "$actual" != "$expected" ]; then
    echo "Ada smoke case failed: expected $expected, got $actual for $expr" >&2
    exit 1
  fi
  index=$((index + 1))
done

echo "verified MIT-labeled upstream Ada Increment source markers from michelou/ada-examples ${ADA_EXAMPLES_COMMIT}; ran ${#cases[@]} local first-slice Ada smoke cases mirroring compatible return arithmetic"
