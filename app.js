import asc from "assemblyscript/asc";

const sourceEl = document.querySelector("#source");
const outputEl = document.querySelector("#output");
const statusEl = document.querySelector("#compileStatus");
const sizeEl = document.querySelector("#binarySize");
const downloadLink = document.querySelector("#downloadLink");
const compileButton = document.querySelector("#compileButton");
const copyButton = document.querySelector("#copyButton");
const outputFormatEl = document.querySelector("#outputFormat");

let wasmBytes = null;
let watText = "";
let compileStdout = "";
let compileStderr = "";
let lastRunResult = null;
let downloadUrl = null;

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
  clearBinary();
  outputEl.textContent = "Compiling...";
  setStatus("Compiling");
  compileButton.disabled = true;
  copyButton.disabled = true;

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

    setBinary(binary, text, runResult, stdout, stderr);
    setStatus("Compiled");
  } catch (error) {
    clearBinary();
    const message = error && error.stack ? error.stack : String(error);
    outputEl.textContent = stderr.trim()
      ? `Compilation failed:\n${message}\n\nCompiler stderr:\n${stderr.trim()}`
      : `Compilation failed:\n${message}`;
    setStatus("Error");
  } finally {
    compileButton.disabled = false;
  }
}

async function copyBinary() {
  if (!wasmBytes) {
    return;
  }

  await navigator.clipboard.writeText(formatBase64(wasmBytes));
  setStatus("Copied base64");
}

compileButton.addEventListener("click", compileAssemblyScript);
copyButton.addEventListener("click", copyBinary);
outputFormatEl.addEventListener("change", renderOutput);
