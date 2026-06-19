#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CHIBICC_COMMIT="${CHIBICC_COMMIT:-90d1f7f199cc55b13c7fdb5839d1409806633fdb}"
BASE_URL="https://raw.githubusercontent.com/rui314/chibicc/${CHIBICC_COMMIT}"
NLSANDLER_COMMIT="${NLSANDLER_COMMIT:-ae12014d2dec14488f3f80d14df4b6d8e4634d7d}"
NLSANDLER_BASE_URL="https://raw.githubusercontent.com/nlsandler/writing-a-c-compiler-tests/${NLSANDLER_COMMIT}"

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

TMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/wasmc-upstream-c-smoke.XXXXXX")"
trap 'rm -rf "$TMP_DIR"' EXIT

fetch_to "$BASE_URL/LICENSE" "$TMP_DIR/LICENSE"
if ! grep -q "MIT License" "$TMP_DIR/LICENSE"; then
  echo "license check failed for chibicc ${CHIBICC_COMMIT}: expected MIT License marker" >&2
  exit 1
fi

fetch_to "$BASE_URL/test/arith.c" "$TMP_DIR/arith.c"
fetch_to "$BASE_URL/test/control.c" "$TMP_DIR/control.c"

grep -q "if (0) x=2;" "$TMP_DIR/control.c" || {
  echo "chibicc control if marker missing" >&2
  exit 1
}
grep -q "else x=3;" "$TMP_DIR/control.c" || {
  echo "chibicc control else marker missing" >&2
  exit 1
}
grep -q "int x; if (0.0) x=3; else x=5;" "$TMP_DIR/control.c" || {
  echo "chibicc control local if/else marker missing" >&2
  exit 1
}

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
  echo "no compatible upstream C arithmetic cases found" >&2
  exit 1
fi

index=0
for case in "${CASES[@]}"; do
  expected="${case%%	*}"
  expr="${case#*	}"
  source="$TMP_DIR/case_${index}.c"
  output="$TMP_DIR/case_${index}"
  cat >"$source" <<SRC
int main(void) {
  return $expr;
}
SRC
  (
    cd "$ROOT"
    cargo run -q -p wasmc -- compile c "$source" -o "$output" >/dev/null
  )
  actual="$(node -e "const fs=require('fs'); WebAssembly.instantiate(fs.readFileSync('$output.wasm'), {}).then(({instance})=>console.log(instance.exports.run()))")"
  if [ "$actual" != "$expected" ]; then
    echo "upstream case failed: expected $expected, got $actual for $expr" >&2
    exit 1
  fi
  index=$((index + 1))
done

echo "ran ${#CASES[@]} MIT-licensed upstream C smoke cases from chibicc ${CHIBICC_COMMIT}"

CONTROL_CASES=(
  $'3\tint x = 0;\n  if (0) {\n    x = 2;\n  } else {\n    x = 3;\n  }\n  return x;'
  $'3\tint x = 5;\n  if (1) {\n    x = 3;\n  } else {\n    x = 4;\n  }\n  return x;'
  $'2\tint x = 0;\n  if (0) {\n    x = 1;\n  } else {\n    if (1) {\n      x = 2;\n    } else {\n      x = 3;\n    }\n  }\n  return x;'
  $'5\tint x = 5;\n  if (1 - 1) {\n    x = 3;\n  } else {\n    x = 5;\n  }\n  return x;'
)

index=0
for case in "${CONTROL_CASES[@]}"; do
  expected="${case%%	*}"
  body="${case#*	}"
  source="$TMP_DIR/control_case_${index}.c"
  output="$TMP_DIR/control_case_${index}"
  cat >"$source" <<SRC
int main(void) {
  $body
}
SRC
  (
    cd "$ROOT"
    cargo run -q -p wasmc -- compile c "$source" -o "$output" >/dev/null
  )
  actual="$(node -e "const fs=require('fs'); WebAssembly.instantiate(fs.readFileSync('$output.wasm'), {}).then(({instance})=>console.log(instance.exports.run()))")"
  if [ "$actual" != "$expected" ]; then
    echo "chibicc-inspired C control case failed: expected $expected, got $actual" >&2
    exit 1
  fi
  index=$((index + 1))
done

echo "verified MIT-licensed chibicc C control-flow markers from ${CHIBICC_COMMIT}; ran ${#CONTROL_CASES[@]} local if/else smoke cases"

fetch_to "$NLSANDLER_BASE_URL/LICENSE" "$TMP_DIR/nlsandler-LICENSE"
if ! grep -q "MIT License" "$TMP_DIR/nlsandler-LICENSE"; then
  echo "license check failed for nlsandler/writing-a-c-compiler-tests ${NLSANDLER_COMMIT}: expected MIT License marker" >&2
  exit 1
fi

mkdir -p "$TMP_DIR/nlsandler"
fetch_to "$NLSANDLER_BASE_URL/tests/chapter_5/valid/add_variables.c" "$TMP_DIR/nlsandler/add_variables.c"
fetch_to "$NLSANDLER_BASE_URL/tests/chapter_5/valid/assign.c" "$TMP_DIR/nlsandler/assign.c"
fetch_to "$NLSANDLER_BASE_URL/tests/chapter_5/valid/return_var.c" "$TMP_DIR/nlsandler/return_var.c"
fetch_to "$NLSANDLER_BASE_URL/tests/chapter_5/valid/kw_var_names.c" "$TMP_DIR/nlsandler/kw_var_names.c"

grep -q "return first_variable + second_variable;" "$TMP_DIR/nlsandler/add_variables.c" || {
  echo "nlsandler add_variables marker missing" >&2
  exit 1
}
grep -q "var0 = 2;" "$TMP_DIR/nlsandler/assign.c" || {
  echo "nlsandler assign marker missing" >&2
  exit 1
}
grep -q "return a;" "$TMP_DIR/nlsandler/return_var.c" || {
  echo "nlsandler return_var marker missing" >&2
  exit 1
}
grep -q "return return_val + void2;" "$TMP_DIR/nlsandler/kw_var_names.c" || {
  echo "nlsandler keyword-prefix variable marker missing" >&2
  exit 1
}
grep -q "//" "$TMP_DIR/nlsandler/kw_var_names.c" || {
  echo "nlsandler comment marker missing" >&2
  exit 1
}

LOCAL_CASES=(
  $'3\tint first_variable = 1;\n  int second_variable = 2;\n  return first_variable + second_variable;'
  $'2\tint var0 = 0;\n  var0 = 2;\n  return var0;'
  $'2\tint a = 2;\n  return a;'
  $'5\t// keyword prefixes are valid identifiers.\n  int return_val = 3;\n  int void2 = 2;\n  return return_val + void2;'
)

index=0
for case in "${LOCAL_CASES[@]}"; do
  expected="${case%%	*}"
  body="${case#*	}"
  source="$TMP_DIR/nlsandler_case_${index}.c"
  output="$TMP_DIR/nlsandler_case_${index}"
  cat >"$source" <<SRC
int main(void) {
  $body
}
SRC
  (
    cd "$ROOT"
    cargo run -q -p wasmc -- compile c "$source" -o "$output" >/dev/null
  )
  actual="$(node -e "const fs=require('fs'); WebAssembly.instantiate(fs.readFileSync('$output.wasm'), {}).then(({instance})=>console.log(instance.exports.run()))")"
  if [ "$actual" != "$expected" ]; then
    echo "nlsandler-inspired C case failed: expected $expected, got $actual" >&2
    exit 1
  fi
  index=$((index + 1))
done

echo "verified MIT-licensed nlsandler C local-variable markers from ${NLSANDLER_COMMIT}; ran ${#LOCAL_CASES[@]} local declaration/comment smoke cases"
