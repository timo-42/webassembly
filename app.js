import asc from "assemblyscript/asc";

const sourceEl = document.querySelector("#source");
const outputEl = document.querySelector("#output");
const statusEl = document.querySelector("#compileStatus");
const sizeEl = document.querySelector("#binarySize");
const downloadLink = document.querySelector("#downloadLink");
const compileButton = document.querySelector("#compileButton");
const copyButton = document.querySelector("#copyButton");
const outputFormatEl = document.querySelector("#outputFormat");
const languageEl = document.querySelector("#language");
const sampleEl = document.querySelector("#sample");

const storageKey = "browser-wasm-compiler-state-v1";

let wasmBytes = null;
let watText = "";
let compileStdout = "";
let compileStderr = "";
let lastRunResult = null;
let lastRunLabel = "main() returned";
let downloadUrl = null;
let wabtPromise = null;
let wasmerPromise = null;

function setStatus(message) {
  statusEl.textContent = message;
}

function normalizePath(path) {
  return path.replace(/^\.?\//, "");
}

function formatHex(bytes) {
  return Array.from(bytes, (byte) => byte.toString(16).padStart(2, "0")).join(" ");
}

function formatBase64(bytes) {
  let binary = "";
  for (const byte of bytes) {
    binary += String.fromCharCode(byte);
  }
  return btoa(binary);
}

function toUint8Array(contents) {
  if (contents instanceof Uint8Array) {
    return contents;
  }

  if (contents instanceof ArrayBuffer) {
    return new Uint8Array(contents);
  }

  return new TextEncoder().encode(String(contents));
}

function clearBinary() {
  wasmBytes = null;
  watText = "";
  compileStdout = "";
  compileStderr = "";
  lastRunResult = null;
  lastRunLabel = "main() returned";
  sizeEl.textContent = "0 bytes";
  copyButton.disabled = true;
  downloadLink.hidden = true;

  if (downloadUrl) {
    URL.revokeObjectURL(downloadUrl);
    downloadUrl = null;
  }
}

function renderOutput() {
  if (!wasmBytes) {
    outputEl.textContent = "Press Compile to generate a WebAssembly binary.";
    return;
  }

  const selectedFormat = outputFormatEl.value;
  const sections = [
    "Compilation succeeded.",
    `Binary size: ${wasmBytes.length} bytes`,
    "",
  ];

  if (selectedFormat === "text") {
    sections.push("Text Format:", watText || "(No text format output emitted.)");
  } else {
    sections.push("Binary Format (hex bytes):", formatHex(wasmBytes), "", "Base64:", formatBase64(wasmBytes));
  }

  if (lastRunResult !== null) {
    sections.push("", `${lastRunLabel}: ${lastRunResult}`);
  }

  if (compileStdout.trim()) {
    sections.push("", "Compiler stdout:", compileStdout.trim());
  }

  if (compileStderr.trim()) {
    sections.push("", "Compiler stderr:", compileStderr.trim());
  }

  outputEl.textContent = sections.join("\n");
}

function setBinary(bytes, text, runResult, stdout, stderr, runLabel = "main() returned") {
  wasmBytes = bytes;
  watText = text;
  lastRunResult = runResult;
  lastRunLabel = runLabel;
  compileStdout = stdout;
  compileStderr = stderr;
  sizeEl.textContent = `${bytes.length} bytes`;
  copyButton.disabled = false;

  downloadUrl = URL.createObjectURL(new Blob([bytes], { type: "application/wasm" }));
  downloadLink.href = downloadUrl;
  downloadLink.hidden = false;

  renderOutput();
}

async function invokeMain(bytes) {
  const { instance } = await WebAssembly.instantiate(bytes, {});
  if (typeof instance.exports.main !== "function") {
    return null;
  }

  return instance.exports.main();
}

async function compileAssemblyScript() {
  const files = {
    "index.ts": sourceEl.value,
  };

  let binary = null;
  let stdout = "";
  let stderr = "";

  try {
    let text = "";
    const result = await asc.main(
      [
        "index.ts",
        "--outFile",
        "output.wasm",
        "--textFile",
        "output.wat",
        "--optimize",
        "--noColors",
      ],
      {
        readFile(name) {
          const key = normalizePath(name);
          return Object.prototype.hasOwnProperty.call(files, key) ? files[key] : null;
        },
        writeFile(name, contents) {
          const outputPath = normalizePath(name);
          if (outputPath === "output.wasm") {
            binary = toUint8Array(contents);
          } else if (outputPath === "output.wat") {
            text = String(contents);
          }
        },
        listFiles() {
          return [];
        },
        stdout: {
          write(chunk) {
            stdout += String(chunk);
          },
        },
        stderr: {
          write(chunk) {
            stderr += String(chunk);
          },
        },
      },
    );

    if (result.error) {
      throw result.error;
    }

    if (!binary || binary.length === 0) {
      throw new Error("AssemblyScript did not emit output.wasm.");
    }

    let runResult = null;
    try {
      runResult = await invokeMain(binary);
    } catch (error) {
      stderr += `\nRuntime invocation skipped: ${error.message || String(error)}`;
    }

    return { binary, text, runResult, stdout, stderr };
  } catch (error) {
    const message = error && error.stack ? error.stack : String(error);
    throw new Error(stderr.trim() ? `${message}\n\nCompiler stderr:\n${stderr.trim()}` : message);
  }
}

const compilers = [
  {
    id: "assemblyscript",
    name: "AssemblyScript",
    outputAdapter: "asc",
    samples: [
      {
        id: "main",
        name: "Return 42",
        source: `export function main(): i32 {
  return 21 + 21;
}
`,
      },
      {
        id: "add",
        name: "Export add",
        source: `export function add(a: i32, b: i32): i32 {
  return a + b;
}

export function main(): i32 {
  return add(20, 22);
}
`,
      },
    ],
    compile: compileAssemblyScript,
  },
  {
    id: "wat",
    name: "WAT",
    outputAdapter: "wabt",
    samples: [
      {
        id: "main",
        name: "Return 42",
        source: `(module
  (func $main (result i32)
    i32.const 42
  )
  (export "main" (func $main))
)
`,
      },
      {
        id: "add",
        name: "Add constants",
        source: `(module
  (func $add (param $a i32) (param $b i32) (result i32)
    local.get $a
    local.get $b
    i32.add
  )
  (func $main (result i32)
    i32.const 20
    i32.const 22
    call $add
  )
  (export "main" (func $main))
)
`,
      },
    ],
    compile: compileWat,
  },
  {
    id: "c",
    name: "C (experimental)",
    outputAdapter: "wasmer-clang",
    samples: [
      {
        id: "hello",
        name: "Hello stdout",
        source: `#include <stdio.h>

int main(void) {
  printf("Hello from C\\n");
  return 0;
}
`,
      },
      {
        id: "loop",
        name: "Loop sum",
        source: `#include <stdio.h>

int main(void) {
  int sum = 0;
  for (int i = 1; i <= 6; i++) {
    sum += i;
  }
  printf("sum=%d\\n", sum);
  return 0;
}
`,
      },
    ],
    compile: compileC,
  },
];

const compilerById = new Map(compilers.map((compiler) => [compiler.id, compiler]));

function getSelectedCompiler() {
  const compiler = compilerById.get(languageEl.value);
  if (!compiler) {
    throw new Error(`Unknown compiler: ${languageEl.value}`);
  }

  return compiler;
}

function getDefaultSample(compiler) {
  return compiler.samples[0];
}

function getSelectedSample(compiler) {
  return compiler.samples.find((sample) => sample.id === sampleEl.value) || getDefaultSample(compiler);
}

function loadSavedState() {
  try {
    const saved = JSON.parse(localStorage.getItem(storageKey));
    return saved && typeof saved === "object" ? saved : null;
  } catch {
    return null;
  }
}

function saveState() {
  try {
    localStorage.setItem(storageKey, JSON.stringify({
      languageId: languageEl.value,
      sampleId: sampleEl.value,
      source: sourceEl.value,
    }));
  } catch {
    // Persistence is a convenience; compilation should still work without it.
  }
}

async function getWabt() {
  if (!wabtPromise) {
    if (typeof globalThis.WabtModule !== "function") {
      throw new Error("WABT compiler did not load.");
    }
    wabtPromise = globalThis.WabtModule();
  }

  return wabtPromise;
}

async function getWasmerSdk() {
  if (!wasmerPromise) {
    wasmerPromise = import("https://unpkg.com/@wasmer/sdk@0.10.0/dist/index.mjs")
      .then(async (sdk) => {
        await sdk.init();
        return sdk;
      });
  }

  return wasmerPromise;
}

async function compileWat() {
  const wabt = await getWabt();
  let module = null;

  try {
    module = wabt.parseWat("input.wat", sourceEl.value);
    module.validate();
    const output = module.toBinary({
      log: true,
      write_debug_names: true,
    });
    const binary = toUint8Array(output.buffer);
    let stderr = "";
    let runResult = null;

    try {
      runResult = await invokeMain(binary);
    } catch (error) {
      stderr += `\nRuntime invocation skipped: ${error.message || String(error)}`;
    }

    return {
      binary,
      text: sourceEl.value,
      runResult,
      stdout: output.log || "",
      stderr,
    };
  } finally {
    if (module) {
      module.destroy();
    }
  }
}

async function compileC() {
  if (!globalThis.crossOriginIsolated) {
    throw new Error(
      "C compilation requires cross-origin isolation. Serve this page with Cross-Origin-Opener-Policy: same-origin and Cross-Origin-Embedder-Policy: require-corp.",
    );
  }

  setStatus("Fetching Clang");
  const { Directory, Wasmer } = await getWasmerSdk();
  const clang = await Wasmer.fromRegistry("clang/clang");
  const project = new Directory();

  await project.writeFile("example.c", sourceEl.value);
  setStatus("Compiling C");

  const instance = await clang.entrypoint.run({
    args: ["/project/example.c", "-o", "/project/example.wasm"],
    mount: { "/project": project },
  });
  const output = await instance.wait();

  if (!output.ok) {
    throw new Error(`Clang failed with exit code ${output.code}:\n${output.stderr}`);
  }

  const binary = toUint8Array(await project.readFile("example.wasm"));
  let text = "";
  let stderr = output.stderr || "";
  let stdout = output.stdout || "";
  let runResult = null;

  try {
    const wabt = await getWabt();
    const module = wabt.readWasm(binary, { readDebugNames: true, threads: true });
    try {
      text = module.toText({ foldExprs: false, inlineExport: false });
    } finally {
      module.destroy();
    }
  } catch (error) {
    stderr += `\nText Format conversion skipped: ${error.message || String(error)}`;
  }

  try {
    setStatus("Running C");
    const compiledProgram = await Wasmer.fromFile(binary);
    const program = await compiledProgram.entrypoint.run();
    const programOutput = await program.wait();
    runResult = programOutput.code;
    stdout += programOutput.stdout ? `\nProgram stdout:\n${programOutput.stdout}` : "";
    stderr += programOutput.stderr ? `\nProgram stderr:\n${programOutput.stderr}` : "";
  } catch (error) {
    stderr += `\nRuntime invocation skipped: ${error.message || String(error)}`;
  }

  return {
    binary,
    text,
    runResult,
    stdout,
    stderr,
    runLabel: "program exit code",
  };
}

async function compileSelectedLanguage() {
  if (compileButton.disabled) {
    return;
  }

  clearBinary();
  outputEl.textContent = "Compiling...";
  setStatus("Compiling");
  compileButton.disabled = true;
  copyButton.disabled = true;

  try {
    const result = await getSelectedCompiler().compile();
    setBinary(result.binary, result.text, result.runResult, result.stdout, result.stderr, result.runLabel);
    setStatus("Compiled");
  } catch (error) {
    clearBinary();
    outputEl.textContent = `Compilation failed:\n${error && error.message ? error.message : String(error)}`;
    setStatus("Error");
  } finally {
    compileButton.disabled = false;
  }
}

function replaceExampleForLanguage() {
  const compiler = getSelectedCompiler();
  populateSampleSelector(compiler);
  sourceEl.value = getDefaultSample(compiler).source;
  clearBinary();
  outputEl.textContent = "Press Compile to generate a WebAssembly binary.";
  setStatus("Ready");
  saveState();
}

function populateLanguageSelector() {
  languageEl.replaceChildren(
    ...compilers.map((compiler) => {
      const option = document.createElement("option");
      option.value = compiler.id;
      option.textContent = compiler.name;
      return option;
    }),
  );
}

function populateSampleSelector(compiler) {
  sampleEl.replaceChildren(
    ...compiler.samples.map((sample) => {
      const option = document.createElement("option");
      option.value = sample.id;
      option.textContent = sample.name;
      return option;
    }),
  );
}

function replaceSourceWithSample() {
  sourceEl.value = getSelectedSample(getSelectedCompiler()).source;
  clearBinary();
  outputEl.textContent = "Press Compile to generate a WebAssembly binary.";
  setStatus("Ready");
  saveState();
}

function restoreInitialState() {
  populateLanguageSelector();

  const saved = loadSavedState();
  if (saved && compilerById.has(saved.languageId)) {
    languageEl.value = saved.languageId;
  }

  const compiler = getSelectedCompiler();
  populateSampleSelector(compiler);

  if (saved && saved.languageId === compiler.id && typeof saved.source === "string") {
    if (compiler.samples.some((sample) => sample.id === saved.sampleId)) {
      sampleEl.value = saved.sampleId;
    }
    sourceEl.value = saved.source;
  } else {
    sourceEl.value = getDefaultSample(compiler).source;
  }

  clearBinary();
  outputEl.textContent = "Press Compile to generate a WebAssembly binary.";
  setStatus("Ready");
}

async function copyBinary() {
  if (!wasmBytes) {
    return;
  }

  await navigator.clipboard.writeText(formatBase64(wasmBytes));
  setStatus("Copied base64");
}

restoreInitialState();

compileButton.addEventListener("click", compileSelectedLanguage);
copyButton.addEventListener("click", copyBinary);
outputFormatEl.addEventListener("change", renderOutput);
languageEl.addEventListener("change", replaceExampleForLanguage);
sampleEl.addEventListener("change", replaceSourceWithSample);
sourceEl.addEventListener("input", saveState);
document.addEventListener("keydown", (event) => {
  if ((event.metaKey || event.ctrlKey) && event.key === "Enter") {
    event.preventDefault();
    compileSelectedLanguage();
  }
});
