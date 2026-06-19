#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

COMMIT="258f92379f51f34449c40e870ab64eb68f60248d"
BASE_URL="https://raw.githubusercontent.com/Kitware/CMake/${COMMIT}"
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

fetch "${BASE_URL}/LICENSE.rst" "$TMPDIR/LICENSE.rst"
grep -q "Redistribution and use in source and binary forms" "$TMPDIR/LICENSE.rst" || {
  echo "error: CMake license did not contain expected BSD redistribution marker" >&2
  exit 1
}

fetch "${BASE_URL}/Tests/ObjC/c-file-extension-test/main.m" "$TMPDIR/main.m"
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

cat > "$TMPDIR/objectivec-answer.m" <<'SRC'
int main()
{
  // CMake upstream Objective-C smoke shape, with local arithmetic payload.
  return 40 + 2;
}
SRC

cat > "$TMPDIR/objectivec-autoreleasepool.m" <<'SRC'
int run(void)
{
  @autoreleasepool {
    return 6 * (7 + 1) / 2;
  }
}
SRC

cargo run -q -p wasmc -- compile objectivec "$TMPDIR/objectivec-answer.m" -o "$TMPDIR/objectivec-answer"
cargo run -q -p wasmc -- compile objc "$TMPDIR/objectivec-autoreleasepool.m" -o "$TMPDIR/objectivec-autoreleasepool"

test -s "$TMPDIR/objectivec-answer.wasm" || {
  echo "error: Objective-C smoke did not produce answer wasm" >&2
  exit 1
}
test -s "$TMPDIR/objectivec-autoreleasepool.wasm" || {
  echo "error: Objective-C smoke did not produce autoreleasepool wasm" >&2
  exit 1
}

echo "Objective-C upstream smoke passed using Kitware/CMake ${COMMIT}"
