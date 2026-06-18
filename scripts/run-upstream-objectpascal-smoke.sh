#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SHARPPASCAL_COMMIT="${SHARPPASCAL_COMMIT:-6761d1aabe65dbfbca8aecf6e9cf3ae53e64effe}"
BASE_URL="https://raw.githubusercontent.com/enif77/SharpPascal/${SHARPPASCAL_COMMIT}"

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

TMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/wasmc-upstream-objectpascal-smoke.XXXXXX")"
trap 'rm -rf "$TMP_DIR"' EXIT

fetch_to "$BASE_URL/LICENSE.txt" "$TMP_DIR/LICENSE.txt"
if ! grep -q "MIT License" "$TMP_DIR/LICENSE.txt"; then
  echo "license check failed for SharpPascal ${SHARPPASCAL_COMMIT}: expected MIT License marker" >&2
  exit 1
fi

# The upstream Pascal resources are broader than this first slice. Download one
# representative MIT-licensed Pascal source to prove the external source and
# license are reachable, then run arithmetic cases wrapped in the supported
# Object Pascal Halt syntax.
fetch_to "$BASE_URL/SharpPascal/Resources/EmptyProg.pas" "$TMP_DIR/EmptyProg.pas"
if ! grep -qi "program" "$TMP_DIR/EmptyProg.pas" ||
   ! grep -qi "begin" "$TMP_DIR/EmptyProg.pas" ||
   ! grep -qi "end" "$TMP_DIR/EmptyProg.pas"; then
  echo "unexpected upstream Pascal resource contents from SharpPascal ${SHARPPASCAL_COMMIT}" >&2
  exit 1
fi

(
  cd "$ROOT"
  cargo build -p wasmc >/dev/null
)

cases=(
  "42	42"
  "21	5 + 20 - 4"
  "47	5 + 6 * 7"
  "15	5 * (9 - 6)"
  "4	(3 + 5) div 2"
  "24	6 * (7 + 1) div 2"
)

index=0
for case in "${cases[@]}"; do
  expected="${case%%	*}"
  expr="${case#*	}"
  source="$TMP_DIR/case_${index}.pas"
  output="$TMP_DIR/case_${index}"
  cat >"$source" <<SRC
program UpstreamSmoke;
begin
  Halt($expr);
end.
SRC
  (
    cd "$ROOT"
    cargo run -q -p wasmc -- compile objectpascal "$source" -o "$output" >/dev/null
  )
  actual="$(node -e "const fs=require('fs'); WebAssembly.instantiate(fs.readFileSync('$output.wasm'), {}).then(({instance})=>console.log(instance.exports.run()))")"
  if [ "$actual" != "$expected" ]; then
    echo "Object Pascal smoke case failed: expected $expected, got $actual for $expr" >&2
    exit 1
  fi
  index=$((index + 1))
done

echo "verified MIT-licensed upstream Pascal source availability from SharpPascal ${SHARPPASCAL_COMMIT}; ran ${#cases[@]} local Object Pascal smoke cases"
