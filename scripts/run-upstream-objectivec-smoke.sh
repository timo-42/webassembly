#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

CMAKE_COMMIT="258f92379f51f34449c40e870ab64eb68f60248d"
CMAKE_BASE_URL="https://raw.githubusercontent.com/Kitware/CMake/${CMAKE_COMMIT}"
OCMOCK_COMMIT="7f6e9e9b6c9ffa19a9040860da9f7a1f202b9f4d"
OCMOCK_BASE_URL="https://raw.githubusercontent.com/erikdoe/ocmock/${OCMOCK_COMMIT}"
TMPDIR="$(mktemp -d)"
trap 'rm -rf "$TMPDIR"' EXIT

fetch() {
  local url="$1"
  local output="$2"
  if ! curl --fail --location --silent --show-error "$url" --output "$output"; then
    echo "error: failed to fetch $url" >&2
    exit 1
  fi
}

fetch "${CMAKE_BASE_URL}/LICENSE.rst" "$TMPDIR/LICENSE.rst"
grep -q "Redistribution and use in source and binary forms" "$TMPDIR/LICENSE.rst" || {
  echo "error: CMake license did not contain expected BSD redistribution marker" >&2
  exit 1
}

fetch "${CMAKE_BASE_URL}/Tests/ObjC/c-file-extension-test/main.m" "$TMPDIR/main.m"
grep -q '#ifndef __OBJC__' "$TMPDIR/main.m" || {
  echo "error: upstream Objective-C fixture is missing __OBJC__ marker" >&2
  exit 1
}
grep -q 'Compiler cannot compile Objective-C' "$TMPDIR/main.m" || {
  echo "error: upstream Objective-C fixture is missing compiler-mode error marker" >&2
  exit 1
}
grep -q 'int main()' "$TMPDIR/main.m" || {
  echo "error: upstream Objective-C fixture is missing int main() marker" >&2
  exit 1
}
grep -q 'return 0;' "$TMPDIR/main.m" || {
  echo "error: upstream Objective-C fixture is missing return marker" >&2
  exit 1
}

fetch "${OCMOCK_BASE_URL}/License.txt" "$TMPDIR/OCMock-License.txt"
grep -q "Apache License" "$TMPDIR/OCMock-License.txt" || {
  echo "error: OCMock license did not contain expected Apache marker" >&2
  exit 1
}

fetch "${OCMOCK_BASE_URL}/Source/OCMockTests/OCMockObjectTests.m" "$TMPDIR/OCMockObjectTests.m"
grep -q 'int i;' "$TMPDIR/OCMockObjectTests.m" || {
  echo "error: OCMock fixture is missing int i marker" >&2
  exit 1
}
grep -q 'int j;' "$TMPDIR/OCMockObjectTests.m" || {
  echo "error: OCMock fixture is missing int j marker" >&2
  exit 1
}
grep -q 'myOpaque.i = 3;' "$TMPDIR/OCMockObjectTests.m" || {
  echo "error: OCMock fixture is missing assignment marker" >&2
  exit 1
}
grep -q 'int actualValue = 0;' "$TMPDIR/OCMockObjectTests.m" || {
  echo "error: OCMock fixture is missing initialized int local marker" >&2
  exit 1
}
grep -q '@autoreleasepool' "$TMPDIR/OCMockObjectTests.m" || {
  echo "error: OCMock fixture is missing autoreleasepool marker" >&2
  exit 1
}

cases=(
  $'42\tint main(void) {\n  int value = 40 + 2;\n  return value;\n}'
  $'42\tint run(void) {\n  int value = 5 + 6 * 7;\n  value = value - 5;\n  return value;\n}'
  $'42\tint run(void) {\n  @autoreleasepool {\n    int value = 0;\n    value = 40 + 2;\n    return value;\n  }\n}'
)

index=0
for case in "${cases[@]}"; do
  expected="${case%%	*}"
  source_text="${case#*	}"
  source="$TMPDIR/objectivec_case_${index}.m"
  output="$TMPDIR/objectivec_case_${index}"
  printf '%s\n' "$source_text" > "$source"
  cargo run -q -p wasmc -- compile objectivec "$source" -o "$output" >/dev/null
  test -s "$output.wasm" || {
    echo "error: Objective-C smoke did not produce wasm for case ${index}" >&2
    exit 1
  }
  actual="$(node -e "const fs=require('fs'); WebAssembly.instantiate(fs.readFileSync('$output.wasm'), {}).then(({instance})=>console.log(instance.exports.run()))")"
  if [ "$actual" != "$expected" ]; then
    echo "Objective-C smoke case failed: expected $expected, got $actual" >&2
    exit 1
  fi
  index=$((index + 1))
done

echo "Objective-C upstream smoke passed using Kitware/CMake ${CMAKE_COMMIT} and Apache-2.0 OCMock ${OCMOCK_COMMIT}; ran ${#cases[@]} local Objective-C smoke cases"
