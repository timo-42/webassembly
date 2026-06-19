const languageSelect = document.querySelector("#languageSelect");
const exampleSelect = document.querySelector("#exampleSelect");
const compileButton = document.querySelector("#compileButton");
const formatButton = document.querySelector("#formatButton");
const copyAdapterButton = document.querySelector("#copyAdapterButton");
const runAdapterTestButton = document.querySelector("#runAdapterTestButton");
const sourceEditor = document.querySelector("#sourceEditor");
const wasmOutput = document.querySelector("#wasmOutput");
const adapterOutput = document.querySelector("#adapterOutput");
const adapterTestOutput = document.querySelector("#adapterTestOutput");
const adapterRunOutput = document.querySelector("#adapterRunOutput");
const statusText = document.querySelector("#statusText");
const wasmMetric = document.querySelector("#wasmMetric");
const downloadLink = document.querySelector("#downloadLink");
const languageSummary = document.querySelector("#languageSummary");
const featureList = document.querySelector("#featureList");
const limitationList = document.querySelector("#limitationList");
const tabButtons = Array.from(document.querySelectorAll("[data-tab]"));
const tabPanels = Array.from(document.querySelectorAll("[data-tab-panel]"));

const storageKey = "wasm-compiler-workbench-v1";
const languageLoaders = {
  ada: () => import("./pkg/adamini/adamini_wasm.js"),
  assembly: () => import("./pkg/asmmini/asmmini_wasm.js"),
  brainfuck: () => import("./pkg/brainfuck/brainfuck_wasm.js"),
  c: () => import("./pkg/cmini/cmini_wasm.js"),
  cpp: () => import("./pkg/cppmini/cppmini_wasm.js"),
  fortran: () => import("./pkg/fortranmini/fortranmini_wasm.js"),
  go: () => import("./pkg/gomini/gomini_wasm.js"),
  objectivec: () => import("./pkg/objcmini/objcmini_wasm.js"),
  objectpascal: () => import("./pkg/pasmini/pasmini_wasm.js"),
  rust: () => import("./pkg/rustmini/rustmini_wasm.js"),
  swift: () => import("./pkg/swiftmini/swiftmini_wasm.js"),
  tinybasic: () => import("./pkg/tinybasic/tinybasic_wasm.js"),
};

const state = {
  modules: new Map(),
  infos: new Map(),
  selectedLanguage: "brainfuck",
  selectedExample: "",
  objectUrl: null,
  wasmBytes: null,
  wabt: null,
};

function setStatus(message) {
  statusText.textContent = message;
}

function activateTab(tabId) {
  for (const button of tabButtons) {
    const selected = button.dataset.tab === tabId;
    button.setAttribute("aria-selected", String(selected));
    button.tabIndex = selected ? 0 : -1;
  }

  for (const panel of tabPanels) {
    panel.hidden = panel.dataset.tabPanel !== tabId;
  }
}

async function loadLanguage(id) {
  if (!state.modules.has(id)) {
    const module = await languageLoaders[id]();
    await module.default();
    state.modules.set(id, module);
    state.infos.set(id, module.language_info());
  }
  return state.modules.get(id);
}

async function loadAllLanguages() {
  for (const id of Object.keys(languageLoaders)) {
    await loadLanguage(id);
  }
}

function getInfo() {
  return state.infos.get(state.selectedLanguage);
}

function getModule() {
  return state.modules.get(state.selectedLanguage);
}

function getSelectedExample() {
  const info = getInfo();
  return info.docs.examples.find((example) => example.id === state.selectedExample) || info.docs.examples[0];
}

function populateLanguages() {
  languageSelect.replaceChildren(
    ...Array.from(state.infos.values()).map((info) => {
      const option = document.createElement("option");
      option.value = info.id;
      option.textContent = info.name;
      return option;
    }),
  );
  languageSelect.value = state.selectedLanguage;
}

function populateExamples() {
  const info = getInfo();
  exampleSelect.replaceChildren(
    ...info.docs.examples.map((example) => {
      const option = document.createElement("option");
      option.value = example.id;
      option.textContent = example.title;
      return option;
    }),
  );
  const selected = info.docs.examples.some((example) => example.id === state.selectedExample)
    ? state.selectedExample
    : info.docs.examples[0]?.id;
  state.selectedExample = selected || "";
  exampleSelect.value = state.selectedExample;
}

function renderLanguageDetails() {
  const info = getInfo();
  languageSummary.textContent = info.docs.summary;
  featureList.replaceChildren(
    ...info.docs.features.map((feature) => detailItem(feature.title, feature.description)),
  );
  limitationList.replaceChildren(
    ...info.docs.limitations.map((limitation) =>
      detailItem(`${limitation.title} (${limitation.status})`, limitation.description),
    ),
  );
}

function detailItem(title, description) {
  const item = document.createElement("li");
  const heading = document.createElement("strong");
  heading.textContent = title;
  const body = document.createElement("span");
  body.textContent = description;
  item.append(heading, body);
  return item;
}

function loadExample() {
  const example = getSelectedExample();
  sourceEditor.value = example?.source || "";
  clearOutputs();
  saveState();
}

function clearOutputs() {
  wasmMetric.textContent = "0 bytes";
  wasmOutput.textContent = "Compile a program to inspect WebAssembly text.";
  adapterOutput.textContent = "Compile a program to generate adapter code.";
  adapterTestOutput.textContent = "Compile a program to see usage code.";
  adapterRunOutput.textContent = "Run the adapter test to see console output.";
  runAdapterTestButton.disabled = true;
  state.wasmBytes = null;
  downloadLink.hidden = true;
  if (state.objectUrl) {
    URL.revokeObjectURL(state.objectUrl);
    state.objectUrl = null;
  }
}

function saveState() {
  localStorage.setItem(
    storageKey,
    JSON.stringify({
      language: state.selectedLanguage,
      example: state.selectedExample,
      source: sourceEditor.value,
    }),
  );
}

function restoreState() {
  try {
    return JSON.parse(localStorage.getItem(storageKey)) || {};
  } catch {
    return {};
  }
}

async function getWabt() {
  if (!state.wabt) {
    if (typeof globalThis.WabtModule !== "function") {
      throw new Error("Local WABT module did not load.");
    }
    state.wabt = await globalThis.WabtModule();
  }
  return state.wabt;
}

async function wasmToWat(bytes) {
  const wabt = await getWabt();
  const module = wabt.readWasm(bytes, { readDebugNames: true });
  try {
    return module.toText({ foldExprs: false, inlineExport: false });
  } finally {
    module.destroy();
  }
}

function normalizeWasmBytes(value) {
  if (value instanceof Uint8Array) return value;
  if (Array.isArray(value)) return new Uint8Array(value);
  return new Uint8Array(value);
}

async function compile() {
  const module = getModule();
  const info = getInfo();
  const source = sourceEditor.value;
  setStatus("Compiling");
  compileButton.disabled = true;
  clearOutputs();

  try {
    const result = module.compile(source);
    if (!result.ok) {
      wasmOutput.textContent = formatDiagnostics(result.diagnostics);
      setStatus("Error");
      return;
    }

    const wasmBytes = normalizeWasmBytes(result.wasm);
    state.wasmBytes = wasmBytes;
    wasmMetric.textContent = `${wasmBytes.length} bytes`;
    state.objectUrl = URL.createObjectURL(new Blob([wasmBytes], { type: "application/wasm" }));
    downloadLink.href = state.objectUrl;
    downloadLink.download = `${info.id}-program.wasm`;
    downloadLink.hidden = false;

    try {
      wasmOutput.textContent = await wasmToWat(wasmBytes);
    } catch (error) {
      wasmOutput.textContent = `WAT conversion failed: ${error.message || String(error)}\n\n${formatHex(wasmBytes)}`;
    }

    const wasmFile = `${info.id}-program.wasm`;
    const adapterFile = `${info.id}-program.js`;
    adapterOutput.textContent = module.adapter(wasmFile);
    adapterTestOutput.textContent = module.adapterTest(adapterFile, state.selectedExample || undefined);
    adapterRunOutput.textContent = "Ready to run. Press Run to execute the compiled program.";
    runAdapterTestButton.disabled = false;
    setStatus(result.diagnostics.length ? "Compiled with warnings" : "Compiled");
  } catch (error) {
    wasmOutput.textContent = error && error.stack ? error.stack : String(error);
    setStatus("Error");
  } finally {
    compileButton.disabled = false;
  }
}

async function runAdapterTest() {
  if (!state.wasmBytes) {
    adapterRunOutput.textContent = "Compile a program before running the adapter test.";
    return;
  }

  runAdapterTestButton.disabled = true;
  setStatus("Running");

  try {
    const example = getSelectedExample();
    const instance = await instantiateCompiledProgram();
    const output = runCompiledProgram(state.selectedLanguage, instance, example?.stdin || "");
    adapterRunOutput.textContent = formatConsoleOutput(output);
    setStatus("Ran");
  } catch (error) {
    adapterRunOutput.textContent = error && error.stack ? error.stack : String(error);
    setStatus("Run error");
  } finally {
    runAdapterTestButton.disabled = false;
  }
}

async function instantiateCompiledProgram() {
  if (state.objectUrl && typeof WebAssembly.instantiateStreaming === "function") {
    try {
      const result = await WebAssembly.instantiateStreaming(fetch(state.objectUrl), {});
      return result.instance;
    } catch {
      // Fall back to byte instantiation for browsers that do not stream blob URLs.
    }
  }

  const result = await WebAssembly.instantiate(state.wasmBytes, {});
  return result.instance;
}

function formatConsoleOutput(output) {
  if (!output) {
    return "console.log\n(no output)";
  }

  return `console.log\n${output}`;
}

function runCompiledProgram(languageId, instance, stdin) {
  if (
    languageId === "ada" ||
    languageId === "assembly" ||
    languageId === "c" ||
    languageId === "cpp" ||
    languageId === "fortran" ||
    languageId === "go" ||
    languageId === "objectivec" ||
    languageId === "objectpascal" ||
    languageId === "rust" ||
    languageId === "swift"
  ) {
    return String(instance.exports.run());
  }

  const inputBytes = new TextEncoder().encode(stdin);
  const inputPtr = 60000;
  const memory = new Uint8Array(instance.exports.memory.buffer);
  memory.set(inputBytes, inputPtr);
  const length = instance.exports.run(inputPtr, inputBytes.length);
  const outputPtr = instance.exports.output_ptr();
  const outputBytes = new Uint8Array(instance.exports.memory.buffer).slice(outputPtr, outputPtr + length);
  const text = new TextDecoder().decode(outputBytes);

  if (languageId === "tinybasic") {
    const status = instance.exports.status();
    const errorLine = instance.exports.error_line();
    return status === 0 ? text : `Runtime error ${status} at line ${errorLine}\n${text}`;
  }

  return text;
}

function formatDiagnostics(diagnostics) {
  return diagnostics
    .map((diagnostic) => {
      const span = diagnostic.span ? `${diagnostic.span.start}..${diagnostic.span.end}: ` : "";
      return `${span}${diagnostic.severity}: ${diagnostic.message}`;
    })
    .join("\n");
}

function formatHex(bytes) {
  return Array.from(bytes, (byte) => byte.toString(16).padStart(2, "0")).join(" ");
}

function selectLanguage(id) {
  state.selectedLanguage = id;
  populateExamples();
  renderLanguageDetails();
  loadExample();
}

async function init() {
  setStatus("Loading");
  activateTab("source");
  await loadAllLanguages();
  const saved = restoreState();
  if (saved.language && state.infos.has(saved.language)) {
    state.selectedLanguage = saved.language;
  }
  state.selectedExample = saved.example || "";
  populateLanguages();
  populateExamples();
  renderLanguageDetails();
  if (saved.language === state.selectedLanguage && saved.source) {
    sourceEditor.value = saved.source;
  } else {
    loadExample();
  }
  setStatus("Ready");
}

languageSelect.addEventListener("change", () => selectLanguage(languageSelect.value));
exampleSelect.addEventListener("change", () => {
  state.selectedExample = exampleSelect.value;
  loadExample();
});
for (const button of tabButtons) {
  button.addEventListener("click", () => activateTab(button.dataset.tab));
  button.addEventListener("keydown", (event) => {
    if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") {
      return;
    }
    event.preventDefault();
    const index = tabButtons.indexOf(button);
    const direction = event.key === "ArrowRight" ? 1 : -1;
    const next = tabButtons[(index + direction + tabButtons.length) % tabButtons.length];
    next.focus();
    activateTab(next.dataset.tab);
  });
}
sourceEditor.addEventListener("input", saveState);
compileButton.addEventListener("click", compile);
formatButton.addEventListener("click", () => {
  sourceEditor.value = getModule().formatSource(sourceEditor.value);
  saveState();
});
copyAdapterButton.addEventListener("click", async () => {
  await navigator.clipboard.writeText(adapterOutput.textContent);
  setStatus("Copied adapter");
});
runAdapterTestButton.addEventListener("click", runAdapterTest);
document.addEventListener("keydown", (event) => {
  if ((event.ctrlKey || event.metaKey) && event.key === "Enter") {
    event.preventDefault();
    compile();
  }
});

init().catch((error) => {
  setStatus("Load error");
  wasmOutput.textContent = error && error.stack ? error.stack : String(error);
});
