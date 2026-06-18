use language_core::{
    CompileMetadata, CompileOutput, Diagnostic, LanguageDocs, LanguageExample, LanguageFeature,
    LanguageInfo, LanguageLimitation, LanguageRuntimeContract, LimitationCategory,
    LimitationStatus, RuntimeExport, Severity, Span,
};
use wasm_encoder::{
    CodeSection, ConstExpr, ExportKind, ExportSection, Function, FunctionSection, GlobalSection,
    GlobalType, Instruction, MemorySection, MemoryType, Module, TypeSection, ValType,
};

const CELL_COUNT: i32 = 30_000;
const OUTPUT_PTR: i32 = 30_000;
const MIN_MEMORY_PAGES: u64 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Op {
    MoveRight,
    MoveLeft,
    Increment,
    Decrement,
    Output,
    Input,
    LoopStart,
    LoopEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Token {
    op: Op,
    offset: usize,
}

pub fn language_info() -> LanguageInfo {
    LanguageInfo {
        id: "brainfuck".to_owned(),
        name: "Brainfuck".to_owned(),
        extensions: vec!["bf".to_owned(), "b".to_owned()],
        capabilities: vec!["compile".to_owned(), "format".to_owned(), "lint".to_owned()],
        docs: language_docs(),
    }
}

pub fn examples() -> Vec<LanguageExample> {
    vec![
        LanguageExample {
            id: "return-byte-42".to_owned(),
            title: "Output byte 42".to_owned(),
            description: "Increments the first cell to 42 and writes it as one output byte."
                .to_owned(),
            source: "++++++++++++++++++++++++++++++++++++++++++.".to_owned(),
            stdin: String::new(),
            expected_stdout: "*".to_owned(),
        },
        LanguageExample {
            id: "echo-one-byte".to_owned(),
            title: "Echo one byte".to_owned(),
            description: "Reads one byte from input and writes it back to output.".to_owned(),
            source: ",.".to_owned(),
            stdin: "A".to_owned(),
            expected_stdout: "A".to_owned(),
        },
        LanguageExample {
            id: "loop-transfer".to_owned(),
            title: "Loop transfer".to_owned(),
            description: "Uses a loop to move a value from one cell to another before output."
                .to_owned(),
            source: "++++++[>+++++++<-]>.".to_owned(),
            stdin: String::new(),
            expected_stdout: "*".to_owned(),
        },
    ]
}

fn language_docs() -> LanguageDocs {
    LanguageDocs {
        summary: "A tiny Brainfuck-to-WebAssembly compiler with byte-oriented input and output."
            .to_owned(),
        description: "Compiles Brainfuck source directly into a standalone WebAssembly module. The implementation is intentionally small and browser-friendly, with a fixed tape, wrapping cell arithmetic, linting for bracket mistakes, and stable formatting."
            .to_owned(),
        features: vec![
            LanguageFeature {
                title: "Eight commands".to_owned(),
                description: "Supports the classic Brainfuck commands > < + - . , [ and ].".to_owned(),
            },
            LanguageFeature {
                title: "Byte output".to_owned(),
                description: "Generated programs write bytes to an exported memory buffer.".to_owned(),
            },
            LanguageFeature {
                title: "Comments by omission".to_owned(),
                description: "Characters that are not Brainfuck commands are ignored by the compiler.".to_owned(),
            },
        ],
        limitations: vec![
            LanguageLimitation {
                category: LimitationCategory::Runtime,
                status: LimitationStatus::Different,
                title: "Fixed wrapping tape".to_owned(),
                description: "The data pointer wraps across a fixed 30,000-cell tape.".to_owned(),
                full_language_behavior: "Brainfuck implementations vary: some trap, grow the tape, or allow unbounded pointer movement.".to_owned(),
                workaround: "Keep programs within the 30,000-cell model or add a future strict/growing tape mode.".to_owned(),
            },
            LanguageLimitation {
                category: LimitationCategory::Io,
                status: LimitationStatus::Different,
                title: "EOF reads zero".to_owned(),
                description: "The input command reads 0 when the input buffer is exhausted.".to_owned(),
                full_language_behavior: "Brainfuck EOF behavior is not standardized; interpreters commonly use 0, -1, or leave the cell unchanged.".to_owned(),
                workaround: "Provide explicit input bytes for examples that depend on input.".to_owned(),
            },
            LanguageLimitation {
                category: LimitationCategory::Types,
                status: LimitationStatus::Intentional,
                title: "8-bit wrapping cells".to_owned(),
                description: "Cells are u8 and + or - wraps at byte boundaries.".to_owned(),
                full_language_behavior: "Some Brainfuck environments use wider cells or configurable overflow behavior.".to_owned(),
                workaround: "Use byte-oriented Brainfuck programs or add a future configurable cell-width option.".to_owned(),
            },
        ],
        examples: examples(),
        runtime: LanguageRuntimeContract {
            description: "Generated modules expose a memory buffer, a run function, and an output pointer. Input bytes should be written outside the tape, for example at byte 60000.".to_owned(),
            exports: vec![
                RuntimeExport {
                    name: "memory".to_owned(),
                    signature: "WebAssembly.Memory".to_owned(),
                    description: "Linear memory containing tape, input, and output buffers.".to_owned(),
                },
                RuntimeExport {
                    name: "run".to_owned(),
                    signature: "(input_ptr: i32, input_len: i32) -> i32".to_owned(),
                    description: "Runs the program and returns the number of output bytes.".to_owned(),
                },
                RuntimeExport {
                    name: "output_ptr".to_owned(),
                    signature: "() -> i32".to_owned(),
                    description: "Returns the memory offset where output bytes begin.".to_owned(),
                },
                RuntimeExport {
                    name: "OUTPUT_PTR".to_owned(),
                    signature: "global i32".to_owned(),
                    description: "Constant global for the output buffer offset.".to_owned(),
                },
            ],
            input: "Write input bytes to exported memory and pass the pointer and byte length to run.".to_owned(),
            output: "Read run's returned byte length from output_ptr() in exported memory.".to_owned(),
        },
    }
}

pub fn compile(source: &str) -> Result<CompileOutput, Vec<Diagnostic>> {
    let tokens = tokenize(source);
    let diagnostics = lint_tokens(&tokens);
    let has_errors = diagnostics
        .iter()
        .any(|diagnostic| diagnostic.severity == Severity::Error);

    if has_errors {
        return Err(diagnostics);
    }

    let wasm = emit_wasm(&tokens);
    let metadata = CompileMetadata {
        wasm_bytes: wasm.len(),
        instructions: tokens.len(),
    };

    Ok(CompileOutput {
        wasm,
        diagnostics,
        metadata,
    })
}

pub fn lint(source: &str) -> Vec<Diagnostic> {
    lint_tokens(&tokenize(source))
}

pub fn format(source: &str) -> String {
    let ops: Vec<char> = source.chars().filter(|ch| is_instruction(*ch)).collect();
    if ops.is_empty() {
        return String::new();
    }

    let mut output = String::new();
    let mut indent = 0usize;
    let mut line_width = 0usize;

    for op in ops {
        if op == ']' {
            indent = indent.saturating_sub(1);
            if !output.ends_with('\n') {
                output.push('\n');
            }
            output.push_str(&"  ".repeat(indent));
            output.push(op);
            output.push('\n');
            line_width = 0;
            continue;
        }

        if line_width == 0 {
            output.push_str(&"  ".repeat(indent));
        }

        output.push(op);
        line_width += 1;

        if op == '[' {
            output.push('\n');
            indent += 1;
            line_width = 0;
        } else if line_width >= 80 {
            output.push('\n');
            line_width = 0;
        }
    }

    if !output.ends_with('\n') {
        output.push('\n');
    }

    output
}

fn tokenize(source: &str) -> Vec<Token> {
    source
        .char_indices()
        .filter_map(|(offset, ch)| {
            let op = match ch {
                '>' => Op::MoveRight,
                '<' => Op::MoveLeft,
                '+' => Op::Increment,
                '-' => Op::Decrement,
                '.' => Op::Output,
                ',' => Op::Input,
                '[' => Op::LoopStart,
                ']' => Op::LoopEnd,
                _ => return None,
            };

            Some(Token { op, offset })
        })
        .collect()
}

fn is_instruction(ch: char) -> bool {
    matches!(ch, '>' | '<' | '+' | '-' | '.' | ',' | '[' | ']')
}

fn lint_tokens(tokens: &[Token]) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    let mut stack: Vec<Token> = Vec::new();
    let mut has_output = false;
    let mut has_input = false;

    for token in tokens {
        match token.op {
            Op::LoopStart => stack.push(*token),
            Op::LoopEnd => {
                if stack.pop().is_none() {
                    diagnostics.push(Diagnostic::error(
                        "unmatched closing bracket",
                        Some(Span::point(token.offset)),
                    ));
                }
            }
            Op::Output => has_output = true,
            Op::Input => has_input = true,
            _ => {}
        }
    }

    for token in stack {
        diagnostics.push(Diagnostic::error(
            "unmatched opening bracket",
            Some(Span::point(token.offset)),
        ));
    }

    if !tokens.is_empty() && !has_output {
        diagnostics.push(Diagnostic::warning(
            "program never writes output",
            tokens.first().map(|token| Span::point(token.offset)),
        ));
    }

    if !tokens.is_empty() && !has_input {
        diagnostics.push(Diagnostic::warning(
            "program never reads input",
            tokens.first().map(|token| Span::point(token.offset)),
        ));
    }

    diagnostics
}

fn emit_wasm(tokens: &[Token]) -> Vec<u8> {
    let mut module = Module::new();

    let mut types = TypeSection::new();
    let run_type = types.len();
    types
        .ty()
        .function([ValType::I32, ValType::I32], [ValType::I32]);
    let output_ptr_type = types.len();
    types.ty().function([], [ValType::I32]);
    module.section(&types);

    let mut functions = FunctionSection::new();
    functions.function(run_type);
    functions.function(output_ptr_type);
    module.section(&functions);

    let mut memories = MemorySection::new();
    memories.memory(MemoryType {
        minimum: MIN_MEMORY_PAGES,
        maximum: None,
        memory64: false,
        shared: false,
        page_size_log2: None,
    });
    module.section(&memories);

    let mut globals = GlobalSection::new();
    globals.global(
        GlobalType {
            val_type: ValType::I32,
            mutable: false,
            shared: false,
        },
        &ConstExpr::i32_const(OUTPUT_PTR),
    );
    module.section(&globals);

    let mut exports = ExportSection::new();
    exports.export("memory", ExportKind::Memory, 0);
    exports.export("run", ExportKind::Func, 0);
    exports.export("output_ptr", ExportKind::Func, 1);
    exports.export("OUTPUT_PTR", ExportKind::Global, 0);
    module.section(&exports);

    let mut code = CodeSection::new();
    code.function(&emit_run_function(tokens));
    code.function(&emit_output_ptr_function());
    module.section(&code);

    module.finish()
}

fn emit_run_function(tokens: &[Token]) -> Function {
    const INPUT_PTR: u32 = 0;
    const INPUT_LEN: u32 = 1;
    const DATA_PTR: u32 = 2;
    const OUTPUT_LEN: u32 = 3;
    const INPUT_INDEX: u32 = 4;

    let mut function = Function::new([(4, ValType::I32)]);

    function.instruction(&Instruction::I32Const(0));
    function.instruction(&Instruction::I32Const(0));
    function.instruction(&Instruction::I32Const(CELL_COUNT));
    function.instruction(&Instruction::MemoryFill(0));

    function.instruction(&Instruction::I32Const(0));
    function.instruction(&Instruction::LocalSet(DATA_PTR));
    function.instruction(&Instruction::I32Const(0));
    function.instruction(&Instruction::LocalSet(OUTPUT_LEN));
    function.instruction(&Instruction::I32Const(0));
    function.instruction(&Instruction::LocalSet(INPUT_INDEX));

    for token in tokens {
        match token.op {
            Op::MoveRight => {
                function.instruction(&Instruction::LocalGet(DATA_PTR));
                function.instruction(&Instruction::I32Const(1));
                function.instruction(&Instruction::I32Add);
                function.instruction(&Instruction::I32Const(CELL_COUNT));
                function.instruction(&Instruction::I32RemU);
                function.instruction(&Instruction::LocalSet(DATA_PTR));
            }
            Op::MoveLeft => {
                function.instruction(&Instruction::LocalGet(DATA_PTR));
                function.instruction(&Instruction::I32Const(CELL_COUNT - 1));
                function.instruction(&Instruction::I32Add);
                function.instruction(&Instruction::I32Const(CELL_COUNT));
                function.instruction(&Instruction::I32RemU);
                function.instruction(&Instruction::LocalSet(DATA_PTR));
            }
            Op::Increment => {
                load_current_cell(&mut function, DATA_PTR);
                function.instruction(&Instruction::I32Const(1));
                function.instruction(&Instruction::I32Add);
                store_current_cell(&mut function, DATA_PTR, 5);
            }
            Op::Decrement => {
                load_current_cell(&mut function, DATA_PTR);
                function.instruction(&Instruction::I32Const(1));
                function.instruction(&Instruction::I32Sub);
                store_current_cell(&mut function, DATA_PTR, 5);
            }
            Op::Output => {
                function.instruction(&Instruction::I32Const(OUTPUT_PTR));
                function.instruction(&Instruction::LocalGet(OUTPUT_LEN));
                function.instruction(&Instruction::I32Add);
                load_current_cell(&mut function, DATA_PTR);
                function.instruction(&Instruction::I32Store8(wasm_encoder::MemArg {
                    offset: 0,
                    align: 0,
                    memory_index: 0,
                }));
                function.instruction(&Instruction::LocalGet(OUTPUT_LEN));
                function.instruction(&Instruction::I32Const(1));
                function.instruction(&Instruction::I32Add);
                function.instruction(&Instruction::LocalSet(OUTPUT_LEN));
            }
            Op::Input => {
                function.instruction(&Instruction::LocalGet(DATA_PTR));
                function.instruction(&Instruction::LocalGet(INPUT_INDEX));
                function.instruction(&Instruction::LocalGet(INPUT_LEN));
                function.instruction(&Instruction::I32LtU);
                function.instruction(&Instruction::If(wasm_encoder::BlockType::Result(
                    ValType::I32,
                )));
                function.instruction(&Instruction::LocalGet(INPUT_PTR));
                function.instruction(&Instruction::LocalGet(INPUT_INDEX));
                function.instruction(&Instruction::I32Add);
                function.instruction(&Instruction::I32Load8U(wasm_encoder::MemArg {
                    offset: 0,
                    align: 0,
                    memory_index: 0,
                }));
                function.instruction(&Instruction::Else);
                function.instruction(&Instruction::I32Const(0));
                function.instruction(&Instruction::End);
                function.instruction(&Instruction::I32Store8(wasm_encoder::MemArg {
                    offset: 0,
                    align: 0,
                    memory_index: 0,
                }));
                function.instruction(&Instruction::LocalGet(INPUT_INDEX));
                function.instruction(&Instruction::I32Const(1));
                function.instruction(&Instruction::I32Add);
                function.instruction(&Instruction::LocalSet(INPUT_INDEX));
            }
            Op::LoopStart => {
                function.instruction(&Instruction::Block(wasm_encoder::BlockType::Empty));
                function.instruction(&Instruction::Loop(wasm_encoder::BlockType::Empty));
                load_current_cell(&mut function, DATA_PTR);
                function.instruction(&Instruction::I32Eqz);
                function.instruction(&Instruction::BrIf(1));
            }
            Op::LoopEnd => {
                load_current_cell(&mut function, DATA_PTR);
                function.instruction(&Instruction::BrIf(0));
                function.instruction(&Instruction::End);
                function.instruction(&Instruction::End);
            }
        }
    }

    function.instruction(&Instruction::LocalGet(OUTPUT_LEN));
    function.instruction(&Instruction::End);
    function
}

fn emit_output_ptr_function() -> Function {
    let mut function = Function::new([]);
    function.instruction(&Instruction::I32Const(OUTPUT_PTR));
    function.instruction(&Instruction::End);
    function
}

fn load_current_cell(function: &mut Function, data_ptr: u32) {
    function.instruction(&Instruction::LocalGet(data_ptr));
    function.instruction(&Instruction::I32Load8U(wasm_encoder::MemArg {
        offset: 0,
        align: 0,
        memory_index: 0,
    }));
}

fn store_current_cell(function: &mut Function, data_ptr: u32, scratch: u32) {
    function.instruction(&Instruction::LocalSet(scratch));
    function.instruction(&Instruction::LocalGet(data_ptr));
    function.instruction(&Instruction::LocalGet(scratch));
    function.instruction(&Instruction::I32Const(255));
    function.instruction(&Instruction::I32And);
    function.instruction(&Instruction::I32Store8(wasm_encoder::MemArg {
        offset: 0,
        align: 0,
        memory_index: 0,
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokenizer_ignores_comments() {
        let tokens = tokenize("++ hello >.");
        let ops: Vec<Op> = tokens.iter().map(|token| token.op).collect();
        assert_eq!(
            ops,
            vec![Op::Increment, Op::Increment, Op::MoveRight, Op::Output]
        );
    }

    #[test]
    fn lint_reports_unmatched_closing_bracket() {
        let diagnostics = lint("++]");
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert_eq!(diagnostics[0].span, Some(Span { start: 2, end: 3 }));
    }

    #[test]
    fn lint_reports_unmatched_opening_bracket() {
        let diagnostics = lint("[++");
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert_eq!(diagnostics[0].span, Some(Span { start: 0, end: 1 }));
    }

    #[test]
    fn formatter_is_stable() {
        let source = "++[>++<-].";
        let first = format(source);
        let second = format(&first);
        assert_eq!(first, second);
    }

    #[test]
    fn compiler_returns_wasm_bytes() {
        let output = compile("++++++++++++++++++++++++++++++++++++++++++.").expect("valid program");
        assert!(output.wasm.starts_with(b"\0asm"));
        assert_eq!(output.metadata.instructions, 43);
        wasmparser::Validator::new()
            .validate_all(&output.wasm)
            .expect("valid wasm module");
    }

    #[test]
    fn compiler_rejects_invalid_brackets() {
        let diagnostics = compile("[++").expect_err("invalid program");
        assert!(diagnostics
            .iter()
            .any(|diagnostic| diagnostic.severity == Severity::Error));
    }

    #[test]
    fn language_info_contains_website_docs() {
        let info = language_info();
        assert!(!info.docs.summary.is_empty());
        assert!(!info.docs.description.is_empty());
        assert!(!info.docs.features.is_empty());
        assert!(!info.docs.limitations.is_empty());
        assert!(!info.docs.examples.is_empty());
        assert!(!info.docs.runtime.exports.is_empty());

        let mut ids = std::collections::HashSet::new();
        for example in &info.docs.examples {
            assert!(ids.insert(example.id.clone()), "duplicate example id");
            assert!(!example.title.is_empty());
            assert!(!example.source.is_empty());
        }

        serde_json::to_string(&info).expect("language info serializes");
    }

    #[test]
    fn documented_examples_compile_and_run() {
        for example in examples() {
            let output = compile(&example.source).expect("example compiles");
            wasmparser::Validator::new()
                .validate_all(&output.wasm)
                .expect("valid wasm module");
            run_node_smoke(&output, &example.stdin, &example.expected_stdout);
        }
    }

    fn run_node_smoke(output: &CompileOutput, input: &str, expected: &str) {
        let wasm_path = std::env::temp_dir().join(format!(
            "brainfuck-runtime-{}-{}.wasm",
            std::process::id(),
            output.metadata.wasm_bytes
        ));
        std::fs::write(&wasm_path, &output.wasm).expect("write wasm fixture");

        let script = r#"
const fs = require("fs");

(async () => {
  const bytes = fs.readFileSync(process.argv[1]);
  const input = Buffer.from(process.argv[2], "utf8");
  const expected = process.argv[3];
  const { instance } = await WebAssembly.instantiate(bytes, {});
  const memory = new Uint8Array(instance.exports.memory.buffer);
  memory.set(input, 60000);
  const len = instance.exports.run(60000, input.length);
  const ptr = instance.exports.output_ptr();
  const output = Buffer.from(memory.slice(ptr, ptr + len)).toString("utf8");

  if (output !== expected) {
    throw new Error(`expected ${JSON.stringify(expected)}, got ${JSON.stringify(output)}`);
  }
})().catch((error) => {
  console.error(error);
  process.exit(1);
});
"#;

        let result = std::process::Command::new("node")
            .arg("-e")
            .arg(script)
            .arg(&wasm_path)
            .arg(input)
            .arg(expected)
            .status();

        let _ = std::fs::remove_file(&wasm_path);

        match result {
            Ok(status) => assert!(status.success(), "node runtime smoke test failed"),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => panic!("failed to run node: {error}"),
        }
    }
}
