# Single-Page In-Browser WASM Playground Plan

## Goal
Build a single static webpage where users paste code in a high-level language on the left and compile it in the browser to WebAssembly, then run it in the same page.

## Recommended Approach (MVP first)
Ship one guaranteed browser-native compile path first:

- **Language**: `AssemblyScript`
- **Why**: `asc` (AssemblyScript compiler) runs as JS/WASM in the browser and directly emits `.wasm`.
- **Flow**:
  - User enters AssemblyScript in left editor.
  - Compile in browser using `asc`.
  - Instantiate emitted module via `WebAssembly.instantiate`.
  - Show exported function output in a result panel.

### MVP behavior (required)

- On page load, the source editor is pre-populated with a small AssemblyScript example.
- Clicking `Compile` immediately compiles the current source entirely in browser.
- If successful, render the result in an output panel with a selector for WebAssembly `Text Format` (`.wat`) or `Binary Format` (`.wasm`, shown as hex/base64), and provide the binary size.
- Keep a visible path for users to download or copy the produced binary.

This keeps the entire system truly static (HTML/CSS/JS only).

## Language feasibility matrix

### Reliable to compile to Wasm in-browser

- **AssemblyScript**
  - Status: **Good**
  - Tooling: `assemblyscript` package (`asc`) runs in browser.

- **C / C++** (via LLVM toolchain in browser)
  - Status: **Possible, heavy**
  - Tooling: Emscripten/Clang in-browser builds (typically `clang.js`-style packs) can produce Wasm modules.
  - Tradeoff: large runtime/toolchain footprint and slower compile time.

- **Go** (TinyGo)
  - Status: **Possible, complex**
  - Tooling: TinyGo targets Wasm; a browser-hosted compiler path is possible but typically much heavier than AssemblyScript and requires careful version-specific glue.

### Not ideal for “code -> Wasm compiler in-browser” (good for running only)

- **Lua**
  - Status: **No common official Lua-to-Wasm compiler for direct code->Wasm in browser**
  - Practical route: run a Lua VM/runtime compiled to Wasm/JS (e.g., Wasm-ported Lua engines), which executes Lua bytecode/scripts but does not provide a mature first-party Lua source-to-Wasm compiler.

- **Python / Ruby / PHP / Java** (single-hosted in-browser runtimes)
  - Status: **Runtime-in-browser, not native source-to-Wasm compilation path**
  - These can run scripts with interpreters in browser, but not a standard direct source-to-Wasm compile pipeline like AssemblyScript.

## MVP implementation plan

### Phase 1 — Static shell + one compiler
1. Create a single HTML page with:
   - Left editor (`textarea` or lightweight code editor) for source input.
   - Language selector (start with AssemblyScript only).
   - Compile button.
   - Output areas:
     - compiled Wasm in `Text Format` or `Binary Format`
     - runtime logs
     - returned value / `stdout`.

2. Add compile pipeline:
   - Import `asc` from CDN/local package.
   - Compile source to Wasm bytes in a Web Worker.
   - Instantiate module.
   - Execute a well-defined exported function (for example `main() -> i32`), and print result.

3. Add hardening:
   - Timeouts for compilation and execution.
   - Memory/performance guardrails.
   - Clear error handling for compile/runtime failures.

### Phase 2 — Add more languages
1. Add **C/C++** via a prebuilt in-browser LLVM/Clang toolchain path.
2. Add optional **TinyGo** path if size/perf budget allows.
3. Add language-specific output adapters (import handling, ABI expectations, required runtime glue).

### Phase 3 — User experience polish
1. Save recent snippets in `localStorage`.
2. Add sample snippets per language.
3. Keep UI minimal and deterministic: source panel left, outputs right.
4. Add keyboard shortcuts and accessibility labels.

## Constraints to enforce
- No backend services for compile/run.
- No hidden cloud compile APIs.
- Keep default load under acceptable size for static delivery.
- Only one page (`index.html`) with bundled assets.

## Immediate next step
- Implement `index.html` + `app.js` for AssemblyScript MVP and validate the compile/instantiate/run loop before expanding language support.
