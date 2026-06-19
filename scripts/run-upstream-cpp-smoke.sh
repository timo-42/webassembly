#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CHIBICC_COMMIT="${CHIBICC_COMMIT:-90d1f7f199cc55b13c7fdb5839d1409806633fdb}"
BASE_URL="https://raw.githubusercontent.com/rui314/chibicc/${CHIBICC_COMMIT}"
NLSANDLER_COMMIT="${NLSANDLER_COMMIT:-ae12014d2dec14488f3f80d14df4b6d8e4634d7d}"
NLSANDLER_BASE_URL="https://raw.githubusercontent.com/nlsandler/writing-a-c-compiler-tests/${NLSANDLER_COMMIT}"
ALGORITHMS_CPP_COMMIT="${ALGORITHMS_CPP_COMMIT:-b9c118fb5dca86f6325e816481959e1e6c360373}"
ALGORITHMS_CPP_BASE_URL="https://raw.githubusercontent.com/TheAlgorithms/C-Plus-Plus/${ALGORITHMS_CPP_COMMIT}"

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

fetch_to "$ALGORITHMS_CPP_BASE_URL/LICENSE" "$TMP_DIR/algorithms-cpp-LICENSE"
if ! grep -q "The MIT License" "$TMP_DIR/algorithms-cpp-LICENSE" ||
  ! grep -q "Permission is hereby granted" "$TMP_DIR/algorithms-cpp-LICENSE"; then
  echo "license check failed for TheAlgorithms/C-Plus-Plus ${ALGORITHMS_CPP_COMMIT}: expected MIT markers" >&2
  exit 1
fi

fetch_to "$ALGORITHMS_CPP_BASE_URL/math/binary_exponent.cpp" "$TMP_DIR/binary_exponent.cpp"
fetch_to "$ALGORITHMS_CPP_BASE_URL/math/eratosthenes.cpp" "$TMP_DIR/eratosthenes.cpp"
fetch_to "$ALGORITHMS_CPP_BASE_URL/numerical_methods/babylonian_method.cpp" "$TMP_DIR/babylonian_method.cpp"
grep -q "int res = 1;" "$TMP_DIR/binary_exponent.cpp" || {
  echo "TheAlgorithms binary_exponent local declaration marker missing" >&2
  exit 1
}
grep -q "res = res \\* a;" "$TMP_DIR/binary_exponent.cpp" || {
  echo "TheAlgorithms binary_exponent assignment marker missing" >&2
  exit 1
}
grep -q "a = a \\* a;" "$TMP_DIR/binary_exponent.cpp" || {
  echo "TheAlgorithms binary_exponent second assignment marker missing" >&2
  exit 1
}
grep -q "return res;" "$TMP_DIR/binary_exponent.cpp" || {
  echo "TheAlgorithms binary_exponent return marker missing" >&2
  exit 1
}
grep -q "auto max = 10000;" "$TMP_DIR/eratosthenes.cpp" || {
  echo "TheAlgorithms eratosthenes auto declaration marker missing" >&2
  exit 1
}
grep -q "auto testcase1 = 125348;" "$TMP_DIR/babylonian_method.cpp" || {
  echo "TheAlgorithms babylonian_method first auto testcase marker missing" >&2
  exit 1
}
grep -q "auto testcase2 = 752080;" "$TMP_DIR/babylonian_method.cpp" || {
  echo "TheAlgorithms babylonian_method second auto testcase marker missing" >&2
  exit 1
}

fetch_to "$NLSANDLER_BASE_URL/LICENSE" "$TMP_DIR/nlsandler-LICENSE"
if ! grep -q "MIT License" "$TMP_DIR/nlsandler-LICENSE"; then
  echo "license check failed for nlsandler/writing-a-c-compiler-tests ${NLSANDLER_COMMIT}: expected MIT License marker" >&2
  exit 1
fi

mkdir -p "$TMP_DIR/nlsandler"
fetch_to "$NLSANDLER_BASE_URL/tests/chapter_5/valid/add_variables.c" "$TMP_DIR/nlsandler/add_variables.c"
fetch_to "$NLSANDLER_BASE_URL/tests/chapter_5/valid/assign.c" "$TMP_DIR/nlsandler/assign.c"
fetch_to "$NLSANDLER_BASE_URL/tests/chapter_5/valid/kw_var_names.c" "$TMP_DIR/nlsandler/kw_var_names.c"

grep -q "return first_variable + second_variable;" "$TMP_DIR/nlsandler/add_variables.c" || {
  echo "nlsandler add_variables marker missing" >&2
  exit 1
}
grep -q "var0 = 2;" "$TMP_DIR/nlsandler/assign.c" || {
  echo "nlsandler assign marker missing" >&2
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
  $'6\t// Mirrors TheAlgorithms binary exponent assignment markers.\n  int base = 2;\n  int result = 1;\n  result = result * base;\n  base = base * base;\n  return result + base;'
  $'3\tint first_variable = 1;\n  int second_variable = 2;\n  return first_variable + second_variable;'
  $'2\tint var0 = 0;\n  var0 = 2;\n  return var0;'
  $'5\t// keyword prefixes are valid identifiers.\n  int return_val = 3;\n  int void2 = 2;\n  return return_val + void2;'
  $'42\t// C++ v3 infers auto locals as i32 values.\n  auto base = 40;\n  auto delta = 2;\n  return base + delta;'
  $'42\tint x = 40;\n  int y = 2;\n  if (y) {\n    x = x + y;\n  }\n  return x;'
  $'5\tauto x = 5;\n  if (0) {\n    x = 3;\n  } else {\n    x = 5;\n  }\n  return x;'
)

index=0
for case in "${LOCAL_CASES[@]}"; do
  expected="${case%%	*}"
  body="${case#*	}"
  source="$TMP_DIR/nlsandler_case_${index}.cpp"
  output="$TMP_DIR/nlsandler_case_${index}"
  cat >"$source" <<SRC
int main() {
  // C++ smoke wraps a compatible MIT C local-variable marker.
  $body
}
SRC
  (
    cd "$ROOT"
    cargo run -q -p wasmc -- compile cpp "$source" -o "$output" >/dev/null
  )
  actual="$(node -e "const fs=require('fs'); WebAssembly.instantiate(fs.readFileSync('$output.wasm'), {}).then(({instance})=>console.log(instance.exports.run()))")"
  if [ "$actual" != "$expected" ]; then
    echo "nlsandler-inspired C++ case failed: expected $expected, got $actual" >&2
    exit 1
  fi
  index=$((index + 1))
done

echo "verified MIT-licensed TheAlgorithms C++ declaration/auto markers from ${ALGORITHMS_CPP_COMMIT} and nlsandler C local-variable markers as C++ from ${NLSANDLER_COMMIT}; ran ${#LOCAL_CASES[@]} local declaration/comment/if/auto smoke cases"
