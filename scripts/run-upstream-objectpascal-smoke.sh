#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SHARPPASCAL_COMMIT="${SHARPPASCAL_COMMIT:-6761d1aabe65dbfbca8aecf6e9cf3ae53e64effe}"
BASE_URL="https://raw.githubusercontent.com/enif77/SharpPascal/${SHARPPASCAL_COMMIT}"
DRK_PASCAL_COMMIT="${DRK_PASCAL_COMMIT:-daafc55624bbaa5956750646a8442a77a5bd94fa}"
DRK_BASE_URL="https://raw.githubusercontent.com/DrkSephy/pascal-compiler/${DRK_PASCAL_COMMIT}"
ZSTD_PASCAL_COMMIT="${ZSTD_PASCAL_COMMIT:-b59c84975927b517cdd47dfae524ec9008228a4e}"
ZSTD_BASE_URL="https://raw.githubusercontent.com/Xelitan/ZSTD-compression-decompression-for-Delphi-Lazarus/${ZSTD_PASCAL_COMMIT}"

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

# The upstream Pascal resources are broader than this slice. Download
# representative MIT-licensed Pascal sources to prove the external sources and
# markers are reachable, then run compatible local programs wrapped in the
# supported Object Pascal syntax.
fetch_to "$BASE_URL/SharpPascal/Resources/EmptyProg.pas" "$TMP_DIR/EmptyProg.pas"
if ! grep -qi "program" "$TMP_DIR/EmptyProg.pas" ||
   ! grep -qi "begin" "$TMP_DIR/EmptyProg.pas" ||
   ! grep -qi "end" "$TMP_DIR/EmptyProg.pas"; then
  echo "unexpected upstream Pascal resource contents from SharpPascal ${SHARPPASCAL_COMMIT}" >&2
  exit 1
fi

fetch_to "$BASE_URL/SharpPascal/Resources/VariablesProg.pas" "$TMP_DIR/VariablesProg.pas"
grep -qi "program VariablesProg" "$TMP_DIR/VariablesProg.pas" || {
  echo "SharpPascal variable program marker missing" >&2
  exit 1
}
grep -qi "var" "$TMP_DIR/VariablesProg.pas" || {
  echo "SharpPascal var marker missing" >&2
  exit 1
}
grep -qi "a, b, c : integer" "$TMP_DIR/VariablesProg.pas" || {
  echo "SharpPascal integer variable marker missing" >&2
  exit 1
}

fetch_to "$DRK_BASE_URL/LICENSE" "$TMP_DIR/drk-LICENSE"
grep -q "The MIT License (MIT)" "$TMP_DIR/drk-LICENSE" || {
  echo "license check failed for DrkSephy/pascal-compiler ${DRK_PASCAL_COMMIT}: expected MIT marker" >&2
  exit 1
}
fetch_to "$DRK_BASE_URL/examples/assignment.pas" "$TMP_DIR/drk-assignment.pas"
fetch_to "$DRK_BASE_URL/examples/if.pas" "$TMP_DIR/drk-if.pas"
grep -qi "var a , b , c : integer" "$TMP_DIR/drk-assignment.pas" || {
  echo "DrkSephy assignment var marker missing" >&2
  exit 1
}
grep -q ":=" "$TMP_DIR/drk-assignment.pas" || {
  echo "DrkSephy assignment operator marker missing" >&2
  exit 1
}
grep -q "b := a \\* 2" "$TMP_DIR/drk-assignment.pas" || {
  echo "DrkSephy assignment expression marker missing" >&2
  exit 1
}
grep -q "PROGRAM IFELSE;" "$TMP_DIR/drk-if.pas" || {
  echo "DrkSephy if program marker missing" >&2
  exit 1
}
grep -q "IF x > 3 THEN" "$TMP_DIR/drk-if.pas" || {
  echo "DrkSephy IF/THEN marker missing" >&2
  exit 1
}
grep -qi "else" "$TMP_DIR/drk-if.pas" || {
  echo "DrkSephy else marker missing" >&2
  exit 1
}

fetch_to "$ZSTD_BASE_URL/LICENSE" "$TMP_DIR/zstd-LICENSE"
grep -q "MIT License" "$TMP_DIR/zstd-LICENSE" || {
  echo "license check failed for ZSTD Pascal ${ZSTD_PASCAL_COMMIT}: expected MIT marker" >&2
  exit 1
}
fetch_to "$ZSTD_BASE_URL/ZstdLib.pas" "$TMP_DIR/ZstdLib.pas"
grep -q "License:     MIT" "$TMP_DIR/ZstdLib.pas" || {
  echo "ZSTD Pascal source license marker missing" >&2
  exit 1
}
grep -q "var OutLen: Integer" "$TMP_DIR/ZstdLib.pas" || {
  echo "ZSTD Pascal integer variable marker missing" >&2
  exit 1
}
grep -q "Exit(False)" "$TMP_DIR/ZstdLib.pas" || {
  echo "ZSTD Pascal Exit marker missing" >&2
  exit 1
}
grep -q "if ZSTD_isError(OutLen) then Exit(False);" "$TMP_DIR/ZstdLib.pas" || {
  echo "ZSTD Pascal if/then Exit marker missing" >&2
  exit 1
}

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
  $'4	var\n  a: Integer;\n  b: Integer;\n  c: Integer;\nbegin\n  a := 8 * 2;\n  b := a * 2;\n  c := b div 8;\n  Halt(c);\nend.'
  $'42	var\n  value: Integer;\nbegin\n  // Exit marker mirrored from MIT Delphi sources.\n  value := 40 + 2;\n  Exit(value);\nend.'
  $'42	var\n  X: Integer;\nbegin\n  x := 40;\n  Halt(X + 2);\nend.'
  $'42	var\n  value: Integer;\nbegin\n  value := 40;\n  if value then\n  begin\n    value := value + 2;\n  end;\n  Halt(value);\nend.'
  $'7	var\n  value: Integer;\nbegin\n  value := 0;\n  if value then\n  begin\n    value := 1;\n  end\n  else\n  begin\n    value := 7;\n  end;\n  Halt(value);\nend.'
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
  if [[ "$expr" == var$'\n'* ]]; then
    cat >"$source" <<SRC
program UpstreamVarSmoke;
$expr
SRC
  fi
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

echo "verified MIT-licensed upstream Pascal variable/assignment/if markers from SharpPascal ${SHARPPASCAL_COMMIT}, DrkSephy/pascal-compiler ${DRK_PASCAL_COMMIT}, and ZSTD Pascal ${ZSTD_PASCAL_COMMIT}; ran ${#cases[@]} local Object Pascal smoke cases"
