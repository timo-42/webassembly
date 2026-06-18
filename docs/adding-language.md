# Adding A Language

Each language is added as a small compiler slice first. Keep the slice small
enough to compile one source string into a runnable WebAssembly binary without a
backend, project directory, package manager, import graph, or linker step.

## Required Touchpoints

1. Add an implementation crate under `crates/<id>`.
2. Add a browser wrapper crate under `crates/<id>-wasm`.
3. Register both crates in the workspace `Cargo.toml`.
4. Add implementation crate dependencies to `crates/wasmc/Cargo.toml`.
5. Register CLI aliases and tests in `crates/wasmc/src/main.rs`.
6. Register adapter generation in `crates/adapter-core/src/lib.rs`.
7. Register the browser package in `site/app.js`.
8. Register the wasm build and `wasm-bindgen` output in `scripts/build-site.sh`.
9. Document the language choice and first slice in `docs/language-selection.md`.
10. Update README workspace, API, build, and language sections.
11. Add a CI smoke script only when upstream tests can be downloaded
    dynamically from a permissively licensed source. Do not commit downloaded
    upstream tests. Smoke scripts must use a temporary directory outside the
    repository, clean it up on exit, verify the upstream license before using
    source files, and fail with explicit error messages when fetches or checks
    fail.
12. Add the CI smoke script to `.github/workflows/ci.yml`.

## First Slice Shape

The first slice should expose the same browser ABI as other language packages:

- `language_info()`
- `compile(source)`
- `lint(source)`
- `formatSource(source)`

For languages whose first slice has no stdin/stdout, prefer the shared runtime
contract:

- generated wasm export: `run() -> i32`
- adapter result: `{ exitCode }`

Use a distinct compiler crate even when the first slice reuses another
language's emitter internally. The public surface, diagnostics, examples, and
future growth path belong to the selected language.

## Verification

Run these checks before preparing a PR-sized commit:

```sh
cargo test --workspace
npm run build:site
```

Run relevant upstream smoke scripts when network access is available:

```sh
bash scripts/run-upstream-c-smoke.sh
bash scripts/run-upstream-cpp-smoke.sh
bash scripts/run-upstream-objectpascal-smoke.sh
bash scripts/run-upstream-rust-smoke.sh
```

The `work/` directory is a local orchestration log and must stay uncommitted.
