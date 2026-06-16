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

let wasmBytes = null;
let watText = "";
let compileStdout = "";
let compileStderr = "";
let lastRunResult = null;
let downloadUrl = null;
let wabtPromise = null;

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
    sections.push("", `main() returned: ${lastRunResult}`);
  }

  if (compileStdout.trim()) {
    sections.push("", "Compiler stdout:", compileStdout.trim());
  }

  if (compileStderr.trim()) {
    sections.push("", "Compiler stderr:", compileStderr.trim());
  }

  outputEl.textContent = sections.join("\n");
}

function setBinary(bytes, text, runResult, stdout, stderr) {
  wasmBytes = bytes;
  watText = text;
  lastRunResult = runResult;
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
    example: `export function main(): i32 {
  return 21 + 21;
}
`,
    compile: compileAssemblyScript,
  },
  {
    id: "wat",
    name: "WAT",
    outputAdapter: "wabt",
    example: `(module
  (func $main (result i32)
    i32.const 42
  )
  (export "main" (func $main))
)
`,
    compile: compileWat,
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

async function getWabt() {
  if (!wabtPromise) {
    if (typeof globalThis.WabtModule !== "function") {
      throw new Error("WABT compiler did not load.");
    }
    wabtPromise = globalThis.WabtModule();
  }

  return wabtPromise;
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

async function compileSelectedLanguage() {
  clearBinary();
  outputEl.textContent = "Compiling...";
  setStatus("Compiling");
  compileButton.disabled = true;
  copyButton.disabled = true;

  try {
    const result = await getSelectedCompiler().compile();
    setBinary(result.binary, result.text, result.runResult, result.stdout, result.stderr);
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
  sourceEl.value = getSelectedCompiler().example;
  clearBinary();
  outputEl.textContent = "Press Compile to generate a WebAssembly binary.";
  setStatus("Ready");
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

async function copyBinary() {
  if (!wasmBytes) {
    return;
  }

  await navigator.clipboard.writeText(formatBase64(wasmBytes));
  setStatus("Copied base64");
}

populateLanguageSelector();
replaceExampleForLanguage();

compileButton.addEventListener("click", compileSelectedLanguage);
copyButton.addEventListener("click", copyBinary);
outputFormatEl.addEventListener("change", renderOutput);
languageEl.addEventListener("change", replaceExampleForLanguage);
