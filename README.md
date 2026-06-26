# Browser WASM Language Tools

This project is the language-tooling layer for a future browser-only
Godbolt-style WebAssembly playground. Each supported source language should be
implemented as a Rust package that can compile to WebAssembly and run in the
browser without a backend service.

## Current Milestone

The current languages are Brainfuck, Tiny BASIC, a third-pass C subset, a
third-pass C++ subset, a third-pass Delphi/Object Pascal subset, a second-pass
Rust subset, a second-pass Go subset, a second-pass Swift subset, a second-pass
Ada subset, a second-pass Fortran subset, a second-pass Assembly subset, and a
second-pass Objective-C subset.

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

The C subset is the first step toward the requested list of popular
compiled-to-binary languages. C++ is the second step, Delphi/Object Pascal is
the third step, Rust is the fourth step, Go is the fifth step, Swift is the
sixth step, Ada is the seventh step, Fortran is the eighth step, Assembly is
the ninth step, and Objective-C is the tenth step:

```text
crates/
  adamini/       Ada subset parser, linter, formatter, and wasm emitter.
  adamini-wasm/  wasm-bindgen wrapper for browser consumers.
  asmmini/       Assembly subset parser, linter, formatter, and wasm emitter.
  asmmini-wasm/  wasm-bindgen wrapper for browser consumers.
  cmini/       C subset parser, linter, formatter, and wasm emitter.
  cmini-wasm/  wasm-bindgen wrapper for browser consumers.
  cppmini/       C++ subset parser, linter, formatter, and wasm emitter.
  cppmini-wasm/  wasm-bindgen wrapper for browser consumers.
  fortranmini/       Fortran subset parser, linter, formatter, and wasm emitter.
  fortranmini-wasm/  wasm-bindgen wrapper for browser consumers.
  gomini/        Go subset parser, linter, formatter, and wasm emitter.
  gomini-wasm/   wasm-bindgen wrapper for browser consumers.
  objcmini/       Objective-C subset parser, linter, formatter, and wasm emitter.
  objcmini-wasm/  wasm-bindgen wrapper for browser consumers.
  pasmini/       Delphi/Object Pascal subset parser, linter, formatter, and wasm emitter.
  pasmini-wasm/  wasm-bindgen wrapper for browser consumers.
  rustmini/       Rust subset parser, linter, formatter, and wasm emitter.
  rustmini-wasm/  wasm-bindgen wrapper for browser consumers.
  swiftmini/       Swift subset parser, linter, formatter, and wasm emitter.
  swiftmini-wasm/  wasm-bindgen wrapper for browser consumers.
```

See [docs/language-selection.md](docs/language-selection.md) for the current
language order, popularity filter, and upstream test policy.

Upstream smoke validation downloads permissively licensed sources at runtime
into temporary directories outside the repository and removes them on exit.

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
cargo build -p adamini-wasm --target wasm32-unknown-unknown
cargo build -p asmmini-wasm --target wasm32-unknown-unknown
cargo build -p cmini-wasm --target wasm32-unknown-unknown
cargo build -p cppmini-wasm --target wasm32-unknown-unknown
cargo build -p fortranmini-wasm --target wasm32-unknown-unknown
cargo build -p gomini-wasm --target wasm32-unknown-unknown
cargo build -p objcmini-wasm --target wasm32-unknown-unknown
cargo build -p pasmini-wasm --target wasm32-unknown-unknown
cargo build -p rustmini-wasm --target wasm32-unknown-unknown
cargo build -p swiftmini-wasm --target wasm32-unknown-unknown
cargo build -p tinybasic-wasm --target wasm32-unknown-unknown
```

The raw artifact is written to:

```text
target/wasm32-unknown-unknown/debug/brainfuck_wasm.wasm
target/wasm32-unknown-unknown/debug/adamini_wasm.wasm
target/wasm32-unknown-unknown/debug/asmmini_wasm.wasm
target/wasm32-unknown-unknown/debug/cmini_wasm.wasm
target/wasm32-unknown-unknown/debug/cppmini_wasm.wasm
target/wasm32-unknown-unknown/debug/fortranmini_wasm.wasm
target/wasm32-unknown-unknown/debug/gomini_wasm.wasm
target/wasm32-unknown-unknown/debug/objcmini_wasm.wasm
target/wasm32-unknown-unknown/debug/pasmini_wasm.wasm
target/wasm32-unknown-unknown/debug/rustmini_wasm.wasm
target/wasm32-unknown-unknown/debug/swiftmini_wasm.wasm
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
cargo run -p wasmc -- compile ada examples/answer.adb
cargo run -p wasmc -- compile assembly examples/answer.asm
cargo run -p wasmc -- compile c examples/answer.c
cargo run -p wasmc -- compile cpp examples/answer.cpp
cargo run -p wasmc -- compile fortran examples/answer.f90
cargo run -p wasmc -- compile go examples/answer.go
cargo run -p wasmc -- compile objectivec examples/answer.m
cargo run -p wasmc -- compile objectpascal examples/answer.pas
cargo run -p wasmc -- compile rust examples/answer.rs
cargo run -p wasmc -- compile swift examples/answer.swift
cargo run -p wasmc -- compile tinybasic examples/answer.bas
```

`wasmc compile <language> <file>` writes `<stem>.wasm` and `<stem>.js` next to
the source file. Use `-o <output-prefix>` to choose a different prefix:

```sh
cargo run -p wasmc -- compile tinybasic program.bas -o dist/program
```

The generated `.js` file is an importable runtime helper for the generated
program wasm. Brainfuck helpers expose `load()`, `run(input)`, and
`runText(input)`. Ada, Assembly, C, C++, Fortran, Go, Objective-C,
Delphi/Object Pascal, Rust, and Swift helpers expose `load()` and `run()`,
returning an `exitCode`. Tiny BASIC helpers expose `load()` and `run(input)`,
returning output text plus runtime status and error line.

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

GitHub Pages is deployed from the `Deploy GitHub Pages` workflow. In the
repository settings, set Pages to use GitHub Actions as the source. Pushes to
`main` publish the generated `dist/` artifact to:

```text
https://timo-42.github.io/webassembly/
```

## Browser API

The `adamini-wasm`, `asmmini-wasm`, `brainfuck-wasm`, `cmini-wasm`,
`cppmini-wasm`, `fortranmini-wasm`, `gomini-wasm`, `objcmini-wasm`,
`pasmini-wasm`, `rustmini-wasm`, `swiftmini-wasm`, and `tinybasic-wasm` crates
expose:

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

## Ada

Ada v2 supports a deliberately small Ada subset:

- `function Main return Integer is begin return expr; end Main;`
- `function Run return Integer is begin return expr; end Run;`
- initialized `Name : Integer := expr;` declarations before `begin`
- `Name := expr;` assignments before the final return
- identifier references in expressions
- one final `return expr;` statement
- signed 32-bit decimal integer literals
- parentheses, unary `+` and `-`, and binary `+ - * /`
- `--` line comments

Generated Ada modules export:

- `run() -> i32`

The JavaScript adapter returns `{ exitCode }` from `run()`.

`mod` is reserved in the parser but intentionally not compiled yet; the current
backend path still lowers through the C subset, which does not have `%` support.

## Assembly

Assembly v2 supports a deliberately small x86-64/Intel-shaped source subset:

- optional `global main`, `global run`, `.globl main`, or `.globl run`
- exactly one `main:` or `run:` entry label
- `mov eax, imm`, `mov ebx, imm`, and register-to-register `mov`
- `add`, `sub`, and `imul` on `eax` or `ebx` with an immediate or supported register source
- `ret`
- signed 32-bit decimal immediates
- `;` and `#` line comments

Generated Assembly modules export:

- `run() -> i32`

The JavaScript adapter returns `{ exitCode }` from `run()`. This subset models
EAX and EBX as WebAssembly i32 locals and returns EAX at `ret`; it does not
parse full NASM or GAS syntax, object files, sections, relocations, stack
frames, memory operands, flags, branches, calls, other registers, ABI behavior,
or machine-code encoding.

## Fortran

Fortran v2 supports a deliberately small free-form subset:

- `program main`
- optional `implicit none`
- initialized scalar `integer :: name = expr` declarations before executable statements
- `name = expr` assignment statements before the final stop
- exactly one final `stop expr` statement
- an optional closing `end`, `end program`, or `end program main`
- signed 32-bit decimal integer literals
- identifier expressions for declared locals
- parentheses, unary `+` and `-`, and binary `+ - * /`
- `!` line comments
- case-insensitive keywords, the `main` program name, and local identifiers

Generated Fortran modules export:

- `run() -> i32`

The JavaScript adapter returns `{ exitCode }` from `run()`. This subset does
not support implicit local creation, multiple declarators, uninitialized
declarations, non-Integer declarations, `contains`, internal or external
procedures, modules, intrinsic procedures, I/O, arrays, derived types, the
Fortran runtime, or fixed-form source.

## C

C v3 supports a deliberately small hosted-C-shaped subset:

- `int main()` and `int main(void)`
- local `int name = expr;` declarations
- `name = expr;` assignments to existing locals
- braced `if (expr) { ... }` statements with optional `else { ... }`
- a final `return expr;` statement
- local variable references in expressions
- signed 32-bit decimal integer literals
- parentheses, unary `+` and `-`, and binary `+ - * /`
- `//` line comments and `/* block comments */`

Generated C modules export:

- `run() -> i32`

The JavaScript adapter returns `{ exitCode }` from `run()`. This slice does not
support uninitialized declarations, declarations inside `if` blocks, unbraced
`if`, early returns, loops, non-`int` types, statements after `return`,
functions beyond `main`, pointers, arrays, structs, the preprocessor, headers,
libc, or linking.

## C++

C++ v3 supports a deliberately small C++ subset:

- `int main()` and `int main(void)`
- local `int name = expr;` declarations
- local `auto name = expr;` declarations inferred as i32 values
- `name = expr;` assignments to existing locals
- braced `if (expr) { ... }` statements with optional `else { ... }`
- a final `return expr;` statement
- local variable references in expressions
- signed 32-bit decimal integer literals
- parentheses, unary `+` and `-`, and binary `+ - * /`
- `//` line comments and `/* block comments */`

Generated C++ modules export:

- `run() -> i32`

The JavaScript adapter returns `{ exitCode }` from `run()`. This slice is still
mostly C-compatible with a tiny `auto` declaration surface; it does not support
namespaces, classes, templates, overloads, references, exceptions, declarations
without initializers, `const auto`, `auto` returns or parameters, braced
initializers, control flow beyond braced `if`/`else`, includes, macros,
`iostream`, or the standard library.

## Delphi/Object Pascal

Delphi/Object Pascal v3 supports a deliberately small program subset:

- optional `program Name;`
- optional `var` declarations with one `name: Integer;` per line
- `begin ... end.`
- `name := expr;` assignments to declared variables
- block `if expr then begin ... end` statements with optional `else begin ... end`
- a final `Halt(expr);` or `Exit(expr);` statement
- variable references in expressions
- signed 32-bit decimal integer literals
- parentheses, unary `+` and `-`, binary `+`, `-`, `*`, and integer `div`
- `{ ... }`, `(* ... *)`, and `//` comments
- case-insensitive keywords and identifiers

Generated Delphi/Object Pascal modules export:

- `run() -> i32`

The JavaScript adapter returns `{ exitCode }` from `run()`. This slice does not
support `uses`, units, comma declarations, initialized declarations, unblocked
`if`, semicolons before `else`, `Halt` or `Exit` inside branches, comparisons,
procedures, functions, strings, records, classes, properties, exceptions,
generics, WriteLn, the Delphi RTL, or Free Pascal compatibility modes.

## Rust

Rust v3 supports a deliberately small exported-function subset:

- `fn main() -> i32` and `pub fn main() -> i32`
- `fn run() -> i32` and `pub fn run() -> i32`
- initialized `let` bindings with optional `mut` and optional `: i32`
- `name = expr;` assignment to mutable locals
- statement-level `if expr { ... }` blocks with optional `else { ... }`
- identifier references in expressions
- one final tail expression or `return expr;`
- signed 32-bit decimal integer literals
- parentheses, unary `+` and `-`, and binary `+ - * /`
- `//` line comments and `/* block comments */`

Generated Rust modules export:

- `run() -> i32`

Source functions named `main` or `run` both compile to the exported wasm
`run()`. The JavaScript adapter returns `{ exitCode }` from `run()`. This slice
does not support Cargo, crates, modules, `use`, patterns beyond local
identifiers, non-`i32` locals, expression `if`, `let` or `return` inside if
blocks, loops, general blocks, macros, traits, generics, ownership analysis,
borrow checking, references, `core`, `std`, panic behavior, or allocators.

## Go

Go v3 supports a deliberately small package subset:

- exactly `package main`
- `func main() int` and `func run() int`
- initialized `var name int = expr` declarations
- short `name := expr` declarations
- `name = expr` assignments to existing locals
- statement-level `if expr { ... }` blocks with optional `else { ... }`
- identifier references in expressions
- one final `return expr` statement in the function body
- signed 32-bit decimal integer literals
- parentheses, unary `+` and `-`, and binary `+ - * /`
- `//` line comments and `/* block comments */`

Generated Go modules export:

- `run() -> i32`

Source functions named `main` or `run` both compile to the exported wasm
`run()`. The JavaScript adapter returns `{ exitCode }` from `run()`. This slice
does not support imports, modules, packages other than `main`, declarations
beyond simple initialized integer locals, uninitialized locals, constants,
multiple assignment, non-`int` local types, declarations or returns inside
`if` blocks, comparisons, loops, calls, methods, interfaces, generics,
goroutines, channels, the standard library, or the Go runtime.

## Swift

Swift v3 supports a deliberately small function subset:

- `func main() -> Int32` and `func run() -> Int32`
- initialized `let name = expr` and `let name: Int32 = expr` bindings
- initialized `var name = expr` and `var name: Int32 = expr` bindings
- `name = expr` assignment to `var` locals
- statement-level `if expr { ... }` blocks with optional `else { ... }`
- identifier references in expressions
- one final tail expression or `return expr`
- signed 32-bit decimal integer literals
- parentheses, unary `+` and `-`, and binary `+ - * /`
- `//` line comments and `/* block comments */`

Generated Swift modules export:

- `run() -> i32`

Source functions named `main` or `run` both compile to the exported wasm
`run()`. The JavaScript adapter returns `{ exitCode }` from `run()`. This slice
does not support imports, modules, SwiftPM, declarations beyond one function,
locals other than simple `Int32` `let`/`var` bindings, Swift `Bool`
conditions, expression `if`, `let`/`var` or `return` inside `if` blocks, calls,
optionals, closures, protocols, generics, classes, structs, enums, Foundation,
the Swift standard library, or the Swift runtime.

## Objective-C

Objective-C v2 supports a deliberately small Foundation-free function subset:

- `int main()` and `int main(void)`
- `int run()` and `int run(void)`
- initialized `int name = expr;` locals before the final return
- `name = expr;` assignment statements before the final return
- exactly one final `return expr;` statement in the function body
- an optional `@autoreleasepool { ... }` wrapper around the statement list
- signed 32-bit decimal integer literals
- identifier expressions for declared locals
- parentheses, unary `+` and `-`, and binary `+ - * /`
- `//` line comments and `/* block comments */`

Generated Objective-C modules export:

- `run() -> i32`

Source functions named `main` or `run` both compile to the exported wasm
`run()`. The JavaScript adapter returns `{ exitCode }` from `run()`. This
subset does not support `#import`, headers, declarations beyond one function,
uninitialized locals, non-`int` locals, statements after `return`,
`@interface`, `@implementation`, message sends, classes, protocols, properties,
selectors, ARC, Foundation, or the Objective-C runtime.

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
