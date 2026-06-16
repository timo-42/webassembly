# Browser WASM Compiler

A single static webpage for compiling AssemblyScript or WebAssembly Text Format (WAT) to WebAssembly directly in the browser.

## What it does

- Loads with a small example in the source editor.
- Supports AssemblyScript and WAT source input.
- Compiles the source in-browser using the selected browser compiler.
- Produces a `.wasm` module without a backend service.
- Shows the compiled result as either:
  - `Text Format` (`.wat`)
  - `Binary Format` (`.wasm`, displayed as hex bytes plus base64)
- Shows binary size, exposes a download link, and invokes an exported `main()` function when available.

## Run locally

Serve the directory with any static file server.

Using `npx http-server`:

```sh
npx http-server . -p 4173 -c-1
```

Using Python 3:

```sh
python3 -m http.server 4173
```

Then open:

```text
http://127.0.0.1:4173/
```

Opening `index.html` directly from the filesystem is not recommended because browser module/import-map behavior is more reliable over HTTP.

## Current scope

The current implementation supports AssemblyScript and WAT. Additional languages should be added only when their compiler can run fully in the browser and produce WebAssembly without a hidden backend service.
