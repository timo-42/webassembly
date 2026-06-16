# Single-Page In-Browser WASM Playground Plan

## Goal
Build a single static webpage where users paste code in a high-level language on the left and compile it in the browser to WebAssembly, then run it in the same page.

## Current approach
Ship a static browser-only playground with the lowest-risk compiler paths first:

- **AssemblyScript**: `asc` runs in the browser and emits `.wasm` plus `.wat`.
- **WAT**: `wabt.js` converts WebAssembly `Text Format` to `Binary Format`.
- **Flow**:
  - User selects a language.
  - The source editor loads a small example for that language.
  - Compile in browser using that language's browser-hosted compiler.
  - Instantiate emitted module via `WebAssembly.instantiate`.
  - Show exported function output in a result panel.

### MVP behavior (required)

- On page load, the source editor is pre-populated with a small AssemblyScript example.
- When switching languages, the source editor is replaced with that language's small example.
- Clicking `Compile` immediately compiles the current source entirely in browser.
- If successful, render the result in an output panel with a selector for WebAssembly `Text Format` (`.wat`) or `Binary Format` (`.wasm`, shown as hex/base64), and provide the binary size.
- Keep a visible path for users to download or copy the produced binary.

This keeps the entire system truly static (HTML/CSS/JS only).

## Language feasibility matrix

### Selection rule

A language should only be added if its compiler can run fully in the browser as JavaScript or WebAssembly and emit a `.wasm` module without a backend service.

### Reliable to compile to Wasm in-browser

- **AssemblyScript**
  - Status: **Implemented / Good**
  - Tooling: `assemblyscript` package (`asc`) runs in browser.

- **WAT**
  - Status: **Implemented / Good**
  - Tooling: `wabt.js` runs in browser and converts WebAssembly `Text Format` to `Binary Format`.
  - Tradeoff: WAT is not a high-level language; it is WebAssembly's textual source format.

- **C / C++** (via LLVM toolchain in browser)
  - Status: **C implemented as experimental / C++ not yet implemented**
  - Tooling: Wasmer's browser-hosted Clang package can produce Wasm modules.
  - Tradeoff: large compiler download, slower compile time, and requires cross-origin isolation headers.

- **MoonBit**
  - Status: **Promising / experimental**
  - Tooling: Wasm-first language with a compiler story that may be embeddable.
  - Tradeoff: needs a proof-of-concept before exposing in the UI.

- **Grain**
  - Status: **Promising / experimental**
  - Tooling: Wasm-first language that compiles directly to WebAssembly.
  - Tradeoff: browser-hosted compiler integration must be validated.

### Possible but not recommended next

- **Go** (TinyGo)
  - Status: **Possible, complex**
  - Tooling: TinyGo targets Wasm; a browser-hosted compiler path is possible but typically much heavier than AssemblyScript and requires careful version-specific glue.

- **Rust**
  - Status: **Good offline Wasm target, poor fit for static in-browser compilation**
  - Tooling: `rustc` / `wasm-pack` are not a simple browser-hosted compiler path.

- **Zig**
  - Status: **Good offline Wasm target, poor fit for static in-browser compilation**
  - Tooling: Zig supports Wasm targets, but browser-hosting the compiler/toolchain is a large integration problem.

### Not ideal for “code -> Wasm compiler in-browser” (good for running only)

- **Lua**
  - Status: **No common official Lua-to-Wasm compiler for direct code->Wasm in browser**
  - Practical route: run a Lua VM/runtime compiled to Wasm/JS (e.g., Wasm-ported Lua engines), which executes Lua bytecode/scripts but does not provide a mature first-party Lua source-to-Wasm compiler.

- **Python / Ruby / PHP / Java** (single-hosted in-browser runtimes)
  - Status: **Runtime-in-browser, not native source-to-Wasm compilation path**
  - These can run scripts with interpreters in browser, but not a standard direct source-to-Wasm compile pipeline like AssemblyScript.

## Implementation roadmap

### Phase 1 — Static shell + browser-native compilers
1. Create a single HTML page with:
   - Left editor (`textarea` or lightweight code editor) for source input.
   - Language selector.
   - Compile button.
   - Output areas:
     - compiled Wasm in `Text Format` or `Binary Format`
     - runtime logs
     - returned value / `stdout`.

2. Add compile pipeline:
   - Import browser-hosted compilers from pinned CDN versions.
   - Compile source to Wasm bytes.
   - Instantiate module.
   - Execute a well-defined exported function (for example `main() -> i32`), and print result.

3. Add hardening:
   - Timeouts for compilation and execution.
   - Memory/performance guardrails.
   - Clear error handling for compile/runtime failures.

### Phase 2 — Compiler registry
1. Refactor compiler definitions into a registry:
   - `id`
   - display name
   - default example
   - compile function
   - expected output adapter
2. Keep `AssemblyScript` and `WAT` as the reference implementations.
3. Use the registry to populate the language selector and replace examples on language change.
4. Status: **implemented**.

### Phase 3 — Add next language
1. Add **C** as the next real high-level language candidate.
2. Treat C as an experimental/heavy compiler path.
3. Validate browser-hosted compiler size, startup time, compile latency, and generated module ABI before exposing it as a default option.
4. Status: **implemented as experimental**; validated under a cross-origin-isolated local server. Keep visible with the experimental label and header requirement documented.

### Phase 4 — Experimental languages
1. Spike **MoonBit** browser compiler integration.
2. Spike **Grain** browser compiler integration.
3. Only add either language to the UI after a proof-of-concept compiles a small `main() -> i32` example fully in browser.
4. Status: **spiked / not ready for UI**.
   - MoonBit has a Wasm toolchain, but current public integration appears Node/bootstrap oriented rather than a drop-in browser compiler API.
   - Grain compiles to WebAssembly, but a stable browser-hosted compiler API/CDN path still needs validation.

### Phase 5 — User experience polish
1. Save recent snippets in `localStorage`.
2. Add sample snippets per language.
3. Keep UI minimal and deterministic: source panel left, outputs right.
4. Add keyboard shortcuts and accessibility labels.
5. Status: **implemented** with local snippet persistence, sample selector, and `Ctrl/Cmd+Enter` compile shortcut.

## Constraints to enforce
- No backend services for compile/run.
- No hidden cloud compile APIs.
- Keep default load under acceptable size for static delivery.
- Only one page (`index.html`) with bundled assets.

## Immediate next step
- Continue improving experimental language coverage only after finding a browser-hosted compiler API that can emit `.wasm` without a backend.
