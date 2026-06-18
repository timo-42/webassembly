# Browser WASM Language Tools

This project is the language-tooling layer for a future browser-only
Godbolt-style WebAssembly playground. Each supported source language should be
implemented as a Rust package that can compile to WebAssembly and run in the
browser without a backend service.

## Current Milestone

The current languages are Brainfuck and Tiny BASIC.

Implemented Brainfuck capabilities:

- compile Brainfuck source into a runnable WebAssembly module
- lint unmatched brackets and basic suspicious programs
- format Brainfuck source into a stable layout
- expose a browser-facing `wasm-bindgen` API

Brainfuck semantics:

- cells are `u8`
- `+` and `-` wrap
- the data pointer starts at cell `0`
- `<` and `>` wrap across a 30,000-cell tape
- `.` writes one byte to an output buffer
- `,` reads one byte from input, with EOF read as `0`

## Workspace Layout

```text
crates/
  language-core/   Shared result, diagnostic, metadata, and language info types.
  brainfuck/       Brainfuck tokenizer, linter, formatter, and wasm emitter.
  brainfuck-wasm/  wasm-bindgen wrapper for browser consumers.
```

Future languages should follow the same split: keep the implementation crate
independent from the browser ABI, then add a thin wasm wrapper crate.

Tiny BASIC follows the same pattern:

```text
crates/
  tinybasic/       Tiny BASIC parser, linter, formatter, and wasm emitter.
  tinybasic-wasm/  wasm-bindgen wrapper for browser consumers.
```

## Language Scope

All supported languages compile exactly one source file at a time. Keep language
packages intentionally simple:

- accept one source string as compiler input
- do not support project directories, module graphs, package managers, or file
  system access
- do not support user-provided include paths, imports, or multi-file linking
- embed any required prelude, standard library, or runtime support inside the
  Rust package or generated WebAssembly module
- keep browser APIs shaped around `compile(source)`, `lint(source)`,
  `formatSource(source)`, and `language_info()`

Future UI work may show examples, tabs, or saved snippets, but compilation
always uses one active source file.

## Build And Test

Run Rust tests:

```sh
cargo test
```

Build the browser package wasm artifact:

```sh
cargo build -p brainfuck-wasm --target wasm32-unknown-unknown
cargo build -p tinybasic-wasm --target wasm32-unknown-unknown
```

The raw artifact is written to:

```text
target/wasm32-unknown-unknown/debug/brainfuck_wasm.wasm
target/wasm32-unknown-unknown/debug/tinybasic_wasm.wasm
```

For browser integration, install `wasm-bindgen-cli` or use `wasm-pack` in a
later UI milestone to generate the JavaScript loader around that wasm artifact.

Build the native CLI:

```sh
cargo build -p wasmc
```

Compile a source file with the native CLI:

```sh
cargo run -p wasmc -- compile brainfuck examples/answer.bf
cargo run -p wasmc -- compile tinybasic examples/answer.bas
```

`wasmc compile <language> <file>` writes `<stem>.wasm` and `<stem>.js` next to
the source file. Use `-o <output-prefix>` to choose a different prefix:

```sh
cargo run -p wasmc -- compile tinybasic program.bas -o dist/program
```

The generated `.js` file is an importable runtime helper for the generated
program wasm. Brainfuck helpers expose `load()`, `run(input)`, and
`runText(input)`. Tiny BASIC helpers expose `load()` and `run(input)`, returning
output text plus runtime status and error line.

## Static Website

The static website source lives in `site/`. The deployable output is generated
into `dist/`.

Install the browser build prerequisites:

```sh
npm install
cargo install wasm-bindgen-cli --version 0.2.125
```

Build the site:

```sh
npm run build:site
```

Serve the generated static files:

```sh
python3 -m http.server 4173 -d dist
```

Then open:

```text
http://127.0.0.1:4173/
```

The website loads the compiler WASM packages locally, vendors WABT locally for
WAT conversion, and has no CDN runtime dependency. Upload the contents of
`dist/` to any static webserver.

## Browser API

The `brainfuck-wasm` and `tinybasic-wasm` crates expose:

- `language_info()`
- `compile(source)`
- `lint(source)`
- `formatSource(source)`

`language_info()` returns website-ready metadata: identifiers, display name,
extensions, capabilities, descriptions, feature lists, limitations, runnable
examples, and generated wasm runtime contracts. Runnable examples are defined
in the compiler crates and reused by the Rust test suite, so examples shown by
the website are expected to compile and run.

`compile(source)` returns a structured result. On success, `wasm` contains the
compiled WebAssembly bytes. On invalid source, `ok` is false and diagnostics
describe the problem.

Generated Brainfuck modules export:

- `memory`
- `run(input_ptr: i32, input_len: i32) -> i32`
- `output_ptr() -> i32`
- `OUTPUT_PTR`

Write input bytes into exported memory at `input_ptr`, call `run`, then read
`run`'s returned byte length from `output_ptr()`.

The generated module clears the Brainfuck tape at the start of each `run`.
Place input bytes outside the tape region, for example at or after byte `60000`
in the exported memory.

## Tiny BASIC

Tiny BASIC v1 supports classic line-numbered programs with one statement per
line:

- `LET A = expr` and `A = expr`
- `PRINT expr` and `PRINT "text"`
- `INPUT A`
- `IF expr relop expr THEN line`
- `GOTO line`
- `GOSUB line`
- `RETURN`
- `END`
- `REM comment`

Values are signed 32-bit integers. Variables are single letters `A` through
`Z`. Strings are supported only as `PRINT` literals.

Generated Tiny BASIC modules export:

- `memory`
- `run(input_ptr: i32, input_len: i32) -> i32`
- `output_ptr() -> i32`
- `status() -> i32`
- `error_line() -> i32`

`run` returns the output byte length. Write input bytes into memory at
`input_ptr`, call `run`, then read output bytes from `output_ptr()`. Runtime
status `0` means OK; nonzero statuses report failures such as divide by zero,
invalid input, bad `RETURN`, `GOSUB` stack overflow, or output overflow.
