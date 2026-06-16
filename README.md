# Browser WASM Compiler

A single static webpage for compiling AssemblyScript, WebAssembly Text Format (WAT), or experimental C to WebAssembly directly in the browser.

## What it does

- Loads with a small example in the source editor.
- Supports AssemblyScript, WAT, and experimental C source input.
- Provides multiple samples per language.
- Saves the current language, sample, and source in `localStorage`.
- Compiles the source in-browser using the selected browser compiler.
- Produces a `.wasm` module without a backend service.
- Shows the compiled result as either:
  - `Text Format` (`.wat`)
  - `Binary Format` (`.wasm`, displayed as hex bytes plus base64)
- Shows binary size, exposes a download link, and invokes an exported `main()` function when available.
- Compiles with `Ctrl+Enter` or `Cmd+Enter`.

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

## Experimental C support

The C compiler uses Wasmer's browser-hosted Clang package. It downloads a large compiler package and requires cross-origin isolation headers:

```text
Cross-Origin-Opener-Policy: same-origin
Cross-Origin-Embedder-Policy: require-corp
```

The basic `npx http-server` and `python3 -m http.server` commands are enough for AssemblyScript and WAT, but not for C.

One local option for C is this header-enabled static server:

```sh
node - <<'NODE'
const http = require("http");
const fs = require("fs");
const path = require("path");
const root = process.cwd();
const types = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm" };

http.createServer((req, res) => {
  const url = new URL(req.url, "http://127.0.0.1:4173");
  const requested = path.normalize(decodeURIComponent(url.pathname)).replace(/^[/\\]+/, "");
  const file = path.join(root, requested || "index.html");
  if (!file.startsWith(root)) return res.writeHead(403).end("Forbidden");
  fs.readFile(file, (error, data) => {
    if (error) return res.writeHead(404).end("Not found");
    res.writeHead(200, {
      "Content-Type": types[path.extname(file)] || "application/octet-stream",
      "Cross-Origin-Opener-Policy": "same-origin",
      "Cross-Origin-Embedder-Policy": "require-corp",
    });
    res.end(data);
  });
}).listen(4173, "127.0.0.1");
NODE
```

## Current scope

The current implementation supports AssemblyScript, WAT, and experimental C. Additional languages should be added only when their compiler can run fully in the browser and produce WebAssembly without a hidden backend service.
