use language_core::{LanguageExample, LanguageInfo};
use std::path::Path;

pub fn adapter_for_language(info: &LanguageInfo, wasm_file_name: &str) -> Option<String> {
    match normalized_language_id(&info.id).as_str() {
        "ada" => Some(exit_code_adapter(info, wasm_file_name, "AdaProgram")),
        "assembly" => Some(exit_code_adapter(info, wasm_file_name, "AssemblyProgram")),
        "brainfuck" => Some(brainfuck_adapter(info, wasm_file_name)),
        "c" => Some(exit_code_adapter(info, wasm_file_name, "CProgram")),
        "cpp" => Some(exit_code_adapter(info, wasm_file_name, "CppProgram")),
        "fortran" => Some(exit_code_adapter(info, wasm_file_name, "FortranProgram")),
        "go" => Some(exit_code_adapter(info, wasm_file_name, "GoProgram")),
        "objectivec" => Some(exit_code_adapter(info, wasm_file_name, "ObjectiveCProgram")),
        "objectpascal" => Some(exit_code_adapter(
            info,
            wasm_file_name,
            "ObjectPascalProgram",
        )),
        "rust" => Some(exit_code_adapter(info, wasm_file_name, "RustProgram")),
        "swift" => Some(exit_code_adapter(info, wasm_file_name, "SwiftProgram")),
        "tinybasic" => Some(tinybasic_adapter(info, wasm_file_name)),
        _ => None,
    }
}

pub fn adapter_test_for_language(
    info: &LanguageInfo,
    adapter_file_name: &str,
    example_id: Option<&str>,
) -> Option<String> {
    let example = select_example(info, example_id);
    match normalized_language_id(&info.id).as_str() {
        "ada" | "assembly" => Some(exit_code_adapter_test(adapter_file_name)),
        "brainfuck" => Some(brainfuck_adapter_test(adapter_file_name, example)),
        "c" | "cpp" | "fortran" | "go" | "objectivec" | "objectpascal" | "rust" | "swift" => {
            Some(exit_code_adapter_test(adapter_file_name))
        }
        "tinybasic" => Some(tinybasic_adapter_test(adapter_file_name, example)),
        _ => None,
    }
}

pub fn wasm_file_name(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("program.wasm")
        .to_owned()
}

fn select_example<'a>(
    info: &'a LanguageInfo,
    example_id: Option<&str>,
) -> Option<&'a LanguageExample> {
    example_id
        .and_then(|id| info.docs.examples.iter().find(|example| example.id == id))
        .or_else(|| info.docs.examples.first())
}

fn normalized_language_id(value: &str) -> String {
    value
        .chars()
        .filter(|ch| *ch != '-' && *ch != '_' && !ch.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect()
}

fn brainfuck_adapter(info: &LanguageInfo, wasm_file_name: &str) -> String {
    let wasm_name = js_string(wasm_file_name);
    let language_name = js_string(&info.name);
    format!(
        r#"const DEFAULT_WASM_URL = new URL("{wasm_name}", import.meta.url);

export const language = "{language_name}";

export async function load(wasmUrl = DEFAULT_WASM_URL) {{
  const module = wasmUrl instanceof WebAssembly.Module
    ? wasmUrl
    : await WebAssembly.compile(await (await fetch(wasmUrl)).arrayBuffer());
  const instance = await WebAssembly.instantiate(module, {{}});
  return new BrainfuckProgram(instance);
}}

export class BrainfuckProgram {{
  constructor(instance) {{
    this.instance = instance;
    this.exports = instance.exports;
    this.memory = this.exports.memory;
  }}

  run(input = new Uint8Array()) {{
    const inputBytes = typeof input === "string" ? new TextEncoder().encode(input) : input;
    const inputPtr = 60000;
    new Uint8Array(this.memory.buffer).set(inputBytes, inputPtr);
    const length = this.exports.run(inputPtr, inputBytes.length);
    const outputPtr = this.exports.output_ptr();
    return new Uint8Array(this.memory.buffer).slice(outputPtr, outputPtr + length);
  }}

  runText(input = "") {{
    return new TextDecoder().decode(this.run(input));
  }}
}}
"#
    )
}

fn tinybasic_adapter(info: &LanguageInfo, wasm_file_name: &str) -> String {
    let wasm_name = js_string(wasm_file_name);
    let language_name = js_string(&info.name);
    format!(
        r#"const DEFAULT_WASM_URL = new URL("{wasm_name}", import.meta.url);

export const language = "{language_name}";

export const Status = Object.freeze({{
  Ok: 0,
  DivideByZero: 1,
  InputError: 2,
  ReturnWithoutGosub: 3,
  GosubStackOverflow: 4,
  OutputOverflow: 5,
}});

export async function load(wasmUrl = DEFAULT_WASM_URL) {{
  const module = wasmUrl instanceof WebAssembly.Module
    ? wasmUrl
    : await WebAssembly.compile(await (await fetch(wasmUrl)).arrayBuffer());
  const instance = await WebAssembly.instantiate(module, {{}});
  return new TinyBasicProgram(instance);
}}

export class TinyBasicProgram {{
  constructor(instance) {{
    this.instance = instance;
    this.exports = instance.exports;
    this.memory = this.exports.memory;
  }}

  run(input = "") {{
    const inputBytes = typeof input === "string" ? new TextEncoder().encode(input) : input;
    const inputPtr = 60000;
    new Uint8Array(this.memory.buffer).set(inputBytes, inputPtr);
    const length = this.exports.run(inputPtr, inputBytes.length);
    const outputPtr = this.exports.output_ptr();
    const bytes = new Uint8Array(this.memory.buffer).slice(outputPtr, outputPtr + length);
    return {{
      bytes,
      text: new TextDecoder().decode(bytes),
      status: this.exports.status(),
      errorLine: this.exports.error_line(),
    }};
  }}
}}
"#
    )
}

fn exit_code_adapter(info: &LanguageInfo, wasm_file_name: &str, class_name: &str) -> String {
    let wasm_name = js_string(wasm_file_name);
    let language_name = js_string(&info.name);
    let class_name = js_identifier(class_name);
    format!(
        r#"const DEFAULT_WASM_URL = new URL("{wasm_name}", import.meta.url);

export const language = "{language_name}";

export async function load(wasmUrl = DEFAULT_WASM_URL) {{
  const module = wasmUrl instanceof WebAssembly.Module
    ? wasmUrl
    : await WebAssembly.compile(await (await fetch(wasmUrl)).arrayBuffer());
  const instance = await WebAssembly.instantiate(module, {{}});
  return new {class_name}(instance);
}}

export class {class_name} {{
  constructor(instance) {{
    this.instance = instance;
    this.exports = instance.exports;
  }}

  run() {{
    return {{
      exitCode: this.exports.run(),
    }};
  }}
}}
"#
    )
}

fn brainfuck_adapter_test(adapter_file_name: &str, example: Option<&LanguageExample>) -> String {
    let input = example.map(|example| example.stdin.as_str()).unwrap_or("");
    format!(
        r#"import {{ load }} from "./{}";

const program = await load();
const output = program.runText({});
console.log(output);
"#,
        js_string(adapter_file_name),
        js_literal(input)
    )
}

fn tinybasic_adapter_test(adapter_file_name: &str, example: Option<&LanguageExample>) -> String {
    let input = example.map(|example| example.stdin.as_str()).unwrap_or("");
    format!(
        r#"import {{ load, Status }} from "./{}";

const program = await load();
const result = program.run({});

if (result.status !== Status.Ok) {{
  throw new Error(`runtime error ${{result.status}} at line ${{result.errorLine}}`);
}}

console.log(result.text);
"#,
        js_string(adapter_file_name),
        js_literal(input)
    )
}

fn exit_code_adapter_test(adapter_file_name: &str) -> String {
    format!(
        r#"import {{ load }} from "./{}";

const program = await load();
const result = program.run();
console.log(String(result.exitCode));
"#,
        js_string(adapter_file_name)
    )
}

fn js_string(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
}

fn js_literal(value: &str) -> String {
    format!("\"{}\"", js_string(value))
}

fn js_identifier(value: &str) -> String {
    value
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '_' || *ch == '$')
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_brainfuck_adapter_and_test() {
        let info = brainfuck_info();
        assert!(adapter_for_language(&info, "program.wasm")
            .expect("adapter")
            .contains("BrainfuckProgram"));
        assert!(adapter_test_for_language(&info, "program.js", None)
            .expect("test")
            .contains("runText"));
    }

    #[test]
    fn generates_tinybasic_adapter_and_test() {
        let info = tinybasic_info();
        assert!(adapter_for_language(&info, "program.wasm")
            .expect("adapter")
            .contains("TinyBasicProgram"));
        assert!(adapter_test_for_language(&info, "program.js", None)
            .expect("test")
            .contains("Status.Ok"));
    }

    #[test]
    fn generates_c_adapter_and_test() {
        let info = c_info();
        assert!(adapter_for_language(&info, "program.wasm")
            .expect("adapter")
            .contains("CProgram"));
        assert!(adapter_test_for_language(&info, "program.js", None)
            .expect("test")
            .contains("exitCode"));
    }

    #[test]
    fn generates_ada_adapter_and_test() {
        let info = ada_info();
        assert!(adapter_for_language(&info, "program.wasm")
            .expect("adapter")
            .contains("AdaProgram"));
        assert!(adapter_test_for_language(&info, "program.js", None)
            .expect("test")
            .contains("exitCode"));
    }

    #[test]
    fn generates_assembly_adapter_and_test() {
        let info = assembly_info();
        assert!(adapter_for_language(&info, "program.wasm")
            .expect("adapter")
            .contains("AssemblyProgram"));
        assert!(adapter_test_for_language(&info, "program.js", None)
            .expect("test")
            .contains("exitCode"));
    }

    #[test]
    fn generates_cpp_adapter_and_test() {
        let info = cpp_info();
        assert!(adapter_for_language(&info, "program.wasm")
            .expect("adapter")
            .contains("CppProgram"));
        assert!(adapter_test_for_language(&info, "program.js", None)
            .expect("test")
            .contains("exitCode"));
    }

    #[test]
    fn generates_fortran_adapter_and_test() {
        let info = fortran_info();
        assert!(adapter_for_language(&info, "program.wasm")
            .expect("adapter")
            .contains("FortranProgram"));
        assert!(adapter_test_for_language(&info, "program.js", None)
            .expect("test")
            .contains("exitCode"));
    }

    #[test]
    fn generates_go_adapter_and_test() {
        let info = go_info();
        assert!(adapter_for_language(&info, "program.wasm")
            .expect("adapter")
            .contains("GoProgram"));
        assert!(adapter_test_for_language(&info, "program.js", None)
            .expect("test")
            .contains("exitCode"));
    }

    #[test]
    fn generates_object_pascal_adapter_and_test() {
        let info = object_pascal_info();
        assert!(adapter_for_language(&info, "program.wasm")
            .expect("adapter")
            .contains("ObjectPascalProgram"));
        assert!(adapter_test_for_language(&info, "program.js", None)
            .expect("test")
            .contains("exitCode"));
    }

    #[test]
    fn generates_objective_c_adapter_and_test() {
        let info = objective_c_info();
        assert!(adapter_for_language(&info, "program.wasm")
            .expect("adapter")
            .contains("ObjectiveCProgram"));
        assert!(adapter_test_for_language(&info, "program.js", None)
            .expect("test")
            .contains("exitCode"));
    }

    #[test]
    fn generates_rust_adapter_and_test() {
        let info = rust_info();
        assert!(adapter_for_language(&info, "program.wasm")
            .expect("adapter")
            .contains("RustProgram"));
        assert!(adapter_test_for_language(&info, "program.js", None)
            .expect("test")
            .contains("exitCode"));
    }

    #[test]
    fn generates_swift_adapter_and_test() {
        let info = swift_info();
        assert!(adapter_for_language(&info, "program.wasm")
            .expect("adapter")
            .contains("SwiftProgram"));
        assert!(adapter_test_for_language(&info, "program.js", None)
            .expect("test")
            .contains("exitCode"));
    }

    fn brainfuck_info() -> LanguageInfo {
        LanguageInfo {
            id: "brainfuck".to_owned(),
            name: "Brainfuck".to_owned(),
            extensions: vec![],
            capabilities: vec![],
            docs: docs(),
        }
    }

    fn tinybasic_info() -> LanguageInfo {
        LanguageInfo {
            id: "tinybasic".to_owned(),
            name: "Tiny BASIC".to_owned(),
            extensions: vec![],
            capabilities: vec![],
            docs: docs(),
        }
    }

    fn c_info() -> LanguageInfo {
        LanguageInfo {
            id: "c".to_owned(),
            name: "C".to_owned(),
            extensions: vec![],
            capabilities: vec![],
            docs: docs(),
        }
    }

    fn ada_info() -> LanguageInfo {
        LanguageInfo {
            id: "ada".to_owned(),
            name: "Ada".to_owned(),
            extensions: vec![],
            capabilities: vec![],
            docs: docs(),
        }
    }

    fn assembly_info() -> LanguageInfo {
        LanguageInfo {
            id: "assembly".to_owned(),
            name: "Assembly".to_owned(),
            extensions: vec![],
            capabilities: vec![],
            docs: docs(),
        }
    }

    fn cpp_info() -> LanguageInfo {
        LanguageInfo {
            id: "cpp".to_owned(),
            name: "C++".to_owned(),
            extensions: vec![],
            capabilities: vec![],
            docs: docs(),
        }
    }

    fn fortran_info() -> LanguageInfo {
        LanguageInfo {
            id: "fortran".to_owned(),
            name: "Fortran".to_owned(),
            extensions: vec![],
            capabilities: vec![],
            docs: docs(),
        }
    }

    fn object_pascal_info() -> LanguageInfo {
        LanguageInfo {
            id: "objectpascal".to_owned(),
            name: "Delphi/Object Pascal".to_owned(),
            extensions: vec![],
            capabilities: vec![],
            docs: docs(),
        }
    }

    fn objective_c_info() -> LanguageInfo {
        LanguageInfo {
            id: "objectivec".to_owned(),
            name: "Objective-C".to_owned(),
            extensions: vec![],
            capabilities: vec![],
            docs: docs(),
        }
    }

    fn go_info() -> LanguageInfo {
        LanguageInfo {
            id: "go".to_owned(),
            name: "Go".to_owned(),
            extensions: vec![],
            capabilities: vec![],
            docs: docs(),
        }
    }

    fn rust_info() -> LanguageInfo {
        LanguageInfo {
            id: "rust".to_owned(),
            name: "Rust".to_owned(),
            extensions: vec![],
            capabilities: vec![],
            docs: docs(),
        }
    }

    fn swift_info() -> LanguageInfo {
        LanguageInfo {
            id: "swift".to_owned(),
            name: "Swift".to_owned(),
            extensions: vec![],
            capabilities: vec![],
            docs: docs(),
        }
    }

    fn docs() -> language_core::LanguageDocs {
        language_core::LanguageDocs {
            summary: String::new(),
            description: String::new(),
            features: vec![],
            limitations: vec![],
            examples: vec![LanguageExample {
                id: "main".to_owned(),
                title: "Main".to_owned(),
                description: String::new(),
                source: String::new(),
                stdin: "42".to_owned(),
                expected_stdout: String::new(),
            }],
            runtime: language_core::LanguageRuntimeContract {
                description: String::new(),
                exports: vec![],
                input: String::new(),
                output: String::new(),
            },
        }
    }
}
