#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
LFORTRAN_COMMIT="${LFORTRAN_COMMIT:-9313a2926958dc8814e892f491a9dc49fe1192a6}"
BASE_URL="https://raw.githubusercontent.com/lfortran/lfortran/${LFORTRAN_COMMIT}"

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

TMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/wasmc-upstream-fortran-smoke.XXXXXX")"
trap 'rm -rf "$TMP_DIR"' EXIT

fetch_to "$BASE_URL/LICENSE" "$TMP_DIR/LICENSE"
if ! grep -q "BSD 3-Clause License" "$TMP_DIR/LICENSE" ||
   ! grep -q "Redistribution and use in source and binary forms" "$TMP_DIR/LICENSE"; then
  echo "license check failed for lfortran/lfortran ${LFORTRAN_COMMIT}: expected BSD-3 markers" >&2
  exit 1
fi

fetch_to "$BASE_URL/tests/stop.f90" "$TMP_DIR/stop.f90"
if ! grep -q "^program stop" "$TMP_DIR/stop.f90" ||
   ! grep -Fq "x = (2+3)*5" "$TMP_DIR/stop.f90" ||
   ! grep -q "if (x == 25) stop" "$TMP_DIR/stop.f90"; then
  echo "unexpected upstream Fortran stop test content" >&2
  exit 1
fi

fetch_to "$BASE_URL/integration_tests/do_loop_02.f90" "$TMP_DIR/do_loop_02.f90"
if ! grep -q "^program main" "$TMP_DIR/do_loop_02.f90" ||
   ! grep -q "i = i + 1" "$TMP_DIR/do_loop_02.f90" ||
   ! grep -q "error stop" "$TMP_DIR/do_loop_02.f90"; then
  echo "unexpected upstream Fortran do-loop test content" >&2
  exit 1
fi

(
  cd "$ROOT"
  cargo build -p wasmc >/dev/null
)

cases=(
  "25	(2 + 3) * 5"
  "5	(2 + 3)"
  "2	7 - 5"
)

index=0
for case in "${cases[@]}"; do
  expected="${case%%	*}"
  expr="${case#*	}"
  source="$TMP_DIR/case_${index}.f90"
  output="$TMP_DIR/case_${index}"
  cat >"$source" <<SRC
program main
  stop $expr
end program main
SRC
  (
    cd "$ROOT"
    cargo run -q -p wasmc -- compile fortran "$source" -o "$output" >/dev/null
  )
  actual="$(node -e "const fs=require('fs'); WebAssembly.instantiate(fs.readFileSync('$output.wasm'), {}).then(({instance})=>console.log(instance.exports.run()))")"
  if [ "$actual" != "$expected" ]; then
    echo "Fortran smoke case failed: expected $expected, got $actual for $expr" >&2
    exit 1
  fi
  index=$((index + 1))
done

echo "verified BSD-3 upstream Fortran stop/arithmetic source markers from lfortran/lfortran ${LFORTRAN_COMMIT}; ran ${#cases[@]} local first-slice Fortran smoke cases mirroring compatible arithmetic"
