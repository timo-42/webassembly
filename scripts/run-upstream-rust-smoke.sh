#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
RUST_COMMIT="${RUST_COMMIT:-c55fad5a9048ad0f7cff2a4867a297647af9392b}"
BASE_URL="https://raw.githubusercontent.com/rust-lang/rust/${RUST_COMMIT}"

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

TMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/wasmc-upstream-rust-smoke.XXXXXX")"
trap 'rm -rf "$TMP_DIR"' EXIT

fetch_to "$BASE_URL/README.md" "$TMP_DIR/README.md"
fetch_to "$BASE_URL/LICENSE-MIT" "$TMP_DIR/LICENSE-MIT"
fetch_to "$BASE_URL/LICENSE-APACHE" "$TMP_DIR/LICENSE-APACHE"
fetch_to "$BASE_URL/COPYRIGHT" "$TMP_DIR/COPYRIGHT"
if ! grep -q "MIT license" "$TMP_DIR/README.md" ||
   ! grep -q "Apache License" "$TMP_DIR/README.md" ||
   ! grep -q "Permission is hereby granted" "$TMP_DIR/LICENSE-MIT" ||
   ! grep -q "Apache License" "$TMP_DIR/LICENSE-APACHE" ||
   ! grep -q "Version 2.0" "$TMP_DIR/LICENSE-APACHE"; then
  echo "license check failed for rust-lang/rust ${RUST_COMMIT}: expected MIT and Apache-2.0 markers" >&2
  exit 1
fi

fetch_to "$BASE_URL/tests/ui/numbers-arithmetic/arith-unsigned.rs" "$TMP_DIR/arith-unsigned.rs"
fetch_to "$BASE_URL/src/tools/clippy/tests/ui/let_and_return.rs" "$TMP_DIR/let_and_return.rs"
fetch_to "$BASE_URL/src/tools/clippy/tests/ui/assign_ops.rs" "$TMP_DIR/assign_ops.rs"
fetch_to "$BASE_URL/src/tools/clippy/tests/ui/if_same_then_else.rs" "$TMP_DIR/if_same_then_else.rs"
fetch_to "$BASE_URL/src/tools/clippy/tests/ui/needless_else.rs" "$TMP_DIR/needless_else.rs"

grep -q "let x = 5;" "$TMP_DIR/let_and_return.rs"
grep -q "x + 1" "$TMP_DIR/let_and_return.rs"
grep -q "return 1;" "$TMP_DIR/let_and_return.rs"
grep -q "let mut a = 5;" "$TMP_DIR/assign_ops.rs"
grep -q "a = a + 1;" "$TMP_DIR/assign_ops.rs"
grep -q "if true {" "$TMP_DIR/if_same_then_else.rs"
grep -q "} else {" "$TMP_DIR/if_same_then_else.rs"
grep -q "let _ = if true { 42 } else { 42 };" "$TMP_DIR/if_same_then_else.rs"
grep -q "if b {" "$TMP_DIR/needless_else.rs"
grep -q "let _ = if b { 1 } else { 2 };" "$TMP_DIR/needless_else.rs"

(
  cd "$ROOT"
  cargo build -p wasmc >/dev/null
)

mapfile -t CASES < <(
  grep -oE 'assert_eq!\([0-9]+u(8|16|32) / [0-9]+u(8|16|32), [0-9]+u(8|16|32)\)' "$TMP_DIR/arith-unsigned.rs" |
    sed -E 's/assert_eq!\(([0-9]+)u(8|16|32) \/ ([0-9]+)u(8|16|32), ([0-9]+)u(8|16|32)\)/\5	\1	\3/' |
    awk -F '\t' '$1 <= 2147483647 && $2 <= 2147483647 && $3 <= 2147483647 { print $1 "\t" $2 " / " $3 }'
)

if [ "${#CASES[@]}" -eq 0 ]; then
  echo "no compatible upstream Rust arithmetic cases found" >&2
  exit 1
fi

index=0
for case in "${CASES[@]}"; do
  expected="${case%%	*}"
  expr="${case#*	}"
  source="$TMP_DIR/case_${index}.rs"
  output="$TMP_DIR/case_${index}"
  cat >"$source" <<SRC
fn main() -> i32 {
    $expr
}
SRC
  (
    cd "$ROOT"
    cargo run -q -p wasmc -- compile rust "$source" -o "$output" >/dev/null
  )
  actual="$(node -e "const fs=require('fs'); WebAssembly.instantiate(fs.readFileSync('$output.wasm'), {}).then(({instance})=>console.log(instance.exports.run()))")"
  if [ "$actual" != "$expected" ]; then
    echo "upstream Rust smoke case failed: expected $expected, got $actual for $expr" >&2
    exit 1
  fi
  index=$((index + 1))
done

local_cases=(
  $'47\treturn 5 + /* upstream smoke keeps comments covered */ 6 * 7;'
  $'42\treturn /* explicit return form */ 42;'
  $'5\tlet x = 5;\n    x'
  $'6\tlet x = 5;\n    x + 1'
  $'6\tlet mut a = 5;\n    a = a + 1;\n    a'
  $'42\tlet mut value: i32 = 40;\n    value = value + 2;\n    value'
  $'2\tlet mut x = 1;\n    x = 2;\n    let y = x;\n    y'
  $'42\tlet mut value: i32 = 40;\n    if 1 {\n        value = value + 2;\n    }\n    value'
  $'42\tlet mut value: i32 = 40;\n    if value {\n        value = value + 2;\n    } else {\n        value = 0;\n    }\n    value'
  $'42\tlet mut value: i32 = 40;\n    if 0 {\n        value = 0;\n    } else {\n        value = value + 2;\n    }\n    return value;'
)

for case in "${local_cases[@]}"; do
  expected="${case%%	*}"
  body="${case#*	}"
  source="$TMP_DIR/extra_${index}.rs"
  output="$TMP_DIR/extra_${index}"
  cat >"$source" <<SRC
fn main() -> i32 {
    $body
}
SRC
  (
    cd "$ROOT"
    cargo run -q -p wasmc -- compile rust "$source" -o "$output" >/dev/null
  )
  actual="$(node -e "const fs=require('fs'); WebAssembly.instantiate(fs.readFileSync('$output.wasm'), {}).then(({instance})=>console.log(instance.exports.run()))")"
  if [ "$actual" != "$expected" ]; then
    echo "Rust local smoke case failed: expected $expected, got $actual for $body" >&2
    exit 1
  fi
  index=$((index + 1))
done

echo "ran ${#CASES[@]} MIT/Apache-licensed upstream Rust arithmetic smoke cases from rust-lang/rust ${RUST_COMMIT}, verified upstream let/assignment/if markers, plus ${#local_cases[@]} local Rust smoke cases"
