#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SWIFT_COMMIT="${SWIFT_COMMIT:-5b92e5c57d0058648761c5de01b7174f00337831}"
BASE_URL="https://raw.githubusercontent.com/swiftlang/swift/${SWIFT_COMMIT}"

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

TMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/wasmc-upstream-swift-smoke.XXXXXX")"
trap 'rm -rf "$TMP_DIR"' EXIT

fetch_to "$BASE_URL/LICENSE.txt" "$TMP_DIR/LICENSE.txt"
if ! grep -q "Apache License" "$TMP_DIR/LICENSE.txt" ||
   ! grep -q "Version 2.0" "$TMP_DIR/LICENSE.txt"; then
  echo "license check failed for swiftlang/swift ${SWIFT_COMMIT}: expected Apache-2.0 markers" >&2
  exit 1
fi

fetch_to "$BASE_URL/test/Interpreter/binary_operator_perf.swift" "$TMP_DIR/binary_operator_perf.swift"
if ! grep -q "var test2 =" "$TMP_DIR/binary_operator_perf.swift" ||
   ! grep -q "CHECK: 100" "$TMP_DIR/binary_operator_perf.swift" ||
   ! grep -q "let kWorldSize = 4096" "$TMP_DIR/binary_operator_perf.swift" ||
   ! grep -q "var ia = i1 + i1 + i1 + i1 + i1 + i1 + i1 + i1 + i1 + i1" "$TMP_DIR/binary_operator_perf.swift" ||
   ! grep -q "let kWorldTileSize = kWorldSize / kWorldTileDivisor" "$TMP_DIR/binary_operator_perf.swift" ||
   ! grep -q "return signedArea" "$TMP_DIR/binary_operator_perf.swift" ||
   ! grep -q "self.year = year" "$TMP_DIR/binary_operator_perf.swift"; then
  echo "unexpected upstream Swift operator test content" >&2
  exit 1
fi
fetch_to "$BASE_URL/test/ASTGen/stmts.swift" "$TMP_DIR/stmts.swift"
if ! grep -q "func test1(e b: Bool)" "$TMP_DIR/stmts.swift" ||
   ! grep -q "if b" "$TMP_DIR/stmts.swift" ||
   ! grep -q "else" "$TMP_DIR/stmts.swift" ||
   ! grep -q "if true {" "$TMP_DIR/stmts.swift" ||
   ! grep -q "return" "$TMP_DIR/stmts.swift"; then
  echo "unexpected upstream Swift statement-if test content" >&2
  exit 1
fi
fetch_to "$BASE_URL/test/Parse/if-else-invalid.swift" "$TMP_DIR/if-else-invalid.swift"
if ! grep -q "expected '{' or 'if' after 'else'" "$TMP_DIR/if-else-invalid.swift" ||
   ! grep -q "} else" "$TMP_DIR/if-else-invalid.swift"; then
  echo "unexpected upstream Swift else parser test content" >&2
  exit 1
fi
fetch_to "$BASE_URL/test/SILGen/assignment.swift" "$TMP_DIR/assignment.swift"
if ! grep -q "p.left = p.right" "$TMP_DIR/assignment.swift" ||
   ! grep -q "D().child = C()" "$TMP_DIR/assignment.swift" ||
   ! grep -q "return ((), ())" "$TMP_DIR/assignment.swift"; then
  echo "unexpected upstream Swift assignment/return test content" >&2
  exit 1
fi

fetch_to "$BASE_URL/test/SILGen/Inputs/multi_file_helper.swift" "$TMP_DIR/multi_file_helper.swift"
if ! grep -q "public var loc, length: Int" "$TMP_DIR/multi_file_helper.swift" ||
   ! grep -q "return loc + length" "$TMP_DIR/multi_file_helper.swift" ||
   ! grep -q "init(_ foo: Int) { self.foo = foo }" "$TMP_DIR/multi_file_helper.swift"; then
  echo "unexpected upstream Swift return/arithmetic/property test content" >&2
  exit 1
fi

(
  cd "$ROOT"
  cargo build -p wasmc >/dev/null
)

expr_cases=(
  "100	1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1"
  "10	1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1"
  "1856	(4096 - (1 * (4096 / 32))) - (4096 / 2) - (4096 / 32) / 2"
)

local_cases=(
  $'42\tvar value: Int32 = 40\n    value = value + 2\n    value'
  $'42\tlet x = 40\n    let y: Int32 = 2\n    x + y'
  $'2\tvar x = 1\n    x = 2\n    let y = x\n    y'
  $'42\tvar value: Int32 = 40\n    if value {\n        value = value + 2\n    }\n    value'
  $'42\tvar value: Int32 = 40\n    if 0 {\n        value = 0\n    } else {\n        value = value + 2\n    }\n    return value'
  $'42\tvar value: Int32 = 0\n    if 1 {\n        if value + 1 {\n            value = 42\n        }\n    }\n    value'
)

index=0
for case in "${expr_cases[@]}"; do
  expected="${case%%	*}"
  expr="${case#*	}"
  source="$TMP_DIR/case_${index}.swift"
  output="$TMP_DIR/case_${index}"
  cat >"$source" <<SRC
func main() -> Int32 {
    return $expr
}
SRC
  (
    cd "$ROOT"
    cargo run -q -p wasmc -- compile swift "$source" -o "$output" >/dev/null
  )
  actual="$(node -e "const fs=require('fs'); WebAssembly.instantiate(fs.readFileSync('$output.wasm'), {}).then(({instance})=>console.log(instance.exports.run()))")"
  if [ "$actual" != "$expected" ]; then
    echo "Swift smoke case failed: expected $expected, got $actual for $expr" >&2
    exit 1
  fi
  index=$((index + 1))
done

for case in "${local_cases[@]}"; do
  expected="${case%%	*}"
  body="${case#*	}"
  source="$TMP_DIR/case_${index}.swift"
  output="$TMP_DIR/case_${index}"
  cat >"$source" <<SRC
func main() -> Int32 {
    $body
}
SRC
  (
    cd "$ROOT"
    cargo run -q -p wasmc -- compile swift "$source" -o "$output" >/dev/null
  )
  actual="$(node -e "const fs=require('fs'); WebAssembly.instantiate(fs.readFileSync('$output.wasm'), {}).then(({instance})=>console.log(instance.exports.run()))")"
  if [ "$actual" != "$expected" ]; then
    echo "Swift local smoke case failed: expected $expected, got $actual for $body" >&2
    exit 1
  fi
  index=$((index + 1))
done

echo "verified Apache-2.0 upstream Swift operator, assignment, and if markers from swiftlang/swift ${SWIFT_COMMIT}; ran ${#expr_cases[@]} arithmetic and ${#local_cases[@]} local Swift smoke cases"
