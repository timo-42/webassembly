use language_core::{
    CompileMetadata, CompileOutput, Diagnostic, LanguageDocs, LanguageExample, LanguageFeature,
    LanguageInfo, LanguageLimitation, LanguageRuntimeContract, LimitationCategory,
    LimitationStatus, RuntimeExport, Span,
};
use wasm_encoder::{
    CodeSection, ExportKind, ExportSection, Function, FunctionSection, Instruction, Module,
    TypeSection, ValType,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DirectiveStyle {
    Global,
    Globl,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EntryLabel {
    Main,
    Run,
}

impl EntryLabel {
    fn as_str(self) -> &'static str {
        match self {
            Self::Main => "main",
            Self::Run => "run",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum InstructionLine {
    Mov { dst: Register, src: Operand },
    Add { dst: Register, src: Operand },
    Sub { dst: Register, src: Operand },
    Imul { dst: Register, src: Operand },
    Ret,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Register {
    Eax,
    Ebx,
}

impl Register {
    fn as_str(self) -> &'static str {
        match self {
            Self::Eax => "eax",
            Self::Ebx => "ebx",
        }
    }

    fn local_index(self) -> u32 {
        match self {
            Self::Eax => 0,
            Self::Ebx => 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Operand {
    Immediate(i32),
    Register(Register),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedProgram {
    directive: Option<DirectiveStyle>,
    entry: EntryLabel,
    instructions: Vec<InstructionLine>,
}

pub fn language_info() -> LanguageInfo {
    LanguageInfo {
        id: "assembly".to_owned(),
        name: "Assembly".to_owned(),
        extensions: vec!["asm".to_owned(), "s".to_owned()],
        capabilities: vec!["compile".to_owned(), "format".to_owned(), "lint".to_owned()],
        docs: language_docs(),
    }
}

pub fn examples() -> Vec<LanguageExample> {
    vec![
        LanguageExample {
            id: "globl-main".to_owned(),
            title: "Global main".to_owned(),
            description: "A tiny Intel-like x86-64 program with an optional global directive."
                .to_owned(),
            source: ".globl main\nmain:\n  mov eax, 42\n  ret\n".to_owned(),
            stdin: String::new(),
            expected_stdout: "42".to_owned(),
        },
        LanguageExample {
            id: "run-label".to_owned(),
            title: "Run label arithmetic".to_owned(),
            description: "Uses a run label, comments, register moves, and arithmetic."
                .to_owned(),
            source: "run:\n  mov eax, 10\n  mov ebx, 5\n  add eax, ebx   ; 15\n  imul eax, 3    # 45\n  sub eax, 2\n  ret\n"
                .to_owned(),
            stdin: String::new(),
            expected_stdout: "43".to_owned(),
        },
    ]
}

fn language_docs() -> LanguageDocs {
    LanguageDocs {
        summary: "A compact Intel-like x86-64 Assembly to WebAssembly compiler for one entry label."
            .to_owned(),
        description: "Compiles a deliberately tiny x86-64/Intel-like Assembly subset directly into a WebAssembly binary. The current slice accepts one main or run label, EAX and EBX register moves, immediate or register arithmetic, comments with ; or #, and ret lowering through the shared run() -> i32 runtime contract."
            .to_owned(),
        features: vec![
            LanguageFeature {
                title: "Tiny entry-point subset".to_owned(),
                description: "Accepts an optional global/.globl directive for main or run plus one main: or run: label.".to_owned(),
            },
            LanguageFeature {
                title: "EAX/EBX arithmetic".to_owned(),
                description: "Supports mov, add, sub, imul, and ret for EAX and EBX with signed decimal immediates or supported register operands.".to_owned(),
            },
            LanguageFeature {
                title: "Assembly comments".to_owned(),
                description: "Supports ; and # line comments before compiling.".to_owned(),
            },
        ],
        limitations: vec![
            LanguageLimitation {
                category: LimitationCategory::Syntax,
                status: LimitationStatus::Partial,
                title: "One label body".to_owned(),
                description: "Only one main: or run: label body with a final ret is accepted.".to_owned(),
                full_language_behavior: "Real x86-64 assembly supports multiple labels, directives, sections, operands, addressing modes, calls, control flow, macros, and assembler-specific syntax.".to_owned(),
                workaround: "Keep examples to one tiny entry label until later Assembly passes add control flow and more directives.".to_owned(),
            },
            LanguageLimitation {
                category: LimitationCategory::Types,
                status: LimitationStatus::Partial,
                title: "Only EAX/EBX with signed 32-bit values".to_owned(),
                description: "The compiler only tracks eax, ebx, and decimal i32 immediate values.".to_owned(),
                full_language_behavior: "x86-64 assembly exposes many registers, operand sizes, memory operands, relocations, and target-specific integer-width behavior.".to_owned(),
                workaround: "Use decimal immediates that fit signed 32-bit arithmetic and keep data in eax or ebx.".to_owned(),
            },
            LanguageLimitation {
                category: LimitationCategory::Tooling,
                status: LimitationStatus::Unsupported,
                title: "No sections, memory operands, syscalls, or linker/runtime".to_owned(),
                description: "The compiler does not implement sections, labels beyond the entry point, memory access, external symbols, syscalls, or assembler/linker behavior yet.".to_owned(),
                full_language_behavior: "Practical Assembly compilation normally involves an assembler, object files, relocations, symbol resolution, platform ABIs, and linked runtime code.".to_owned(),
                workaround: "Use pure exit-code examples that only mutate eax and return.".to_owned(),
            },
        ],
        examples: examples(),
        runtime: LanguageRuntimeContract {
            description: "Generated modules export a run function that executes the tiny Assembly entry body and returns eax as an i32. Source labels named main or run both compile to that export.".to_owned(),
            exports: vec![RuntimeExport {
                name: "run".to_owned(),
                signature: "() -> i32".to_owned(),
                description: "Runs the compiled Assembly subset body and returns eax as an i32 value.".to_owned(),
            }],
            input: "No stdin is read in the current Assembly subset.".to_owned(),
            output: "The JavaScript adapter reports run() as an exitCode number.".to_owned(),
        },
    }
}

pub fn compile(source: &str) -> Result<CompileOutput, Vec<Diagnostic>> {
    let program = parse(source)?;
    let wasm = emit_wasm(&program.instructions);
    Ok(CompileOutput {
        metadata: CompileMetadata {
            wasm_bytes: wasm.len(),
            instructions: program.instructions.len(),
        },
        wasm,
        diagnostics: Vec::new(),
    })
}

pub fn lint(source: &str) -> Vec<Diagnostic> {
    match parse(source) {
        Ok(_) => Vec::new(),
        Err(diagnostics) => diagnostics,
    }
}

pub fn format(source: &str) -> String {
    match parse(source) {
        Ok(program) => {
            let mut formatted = String::new();
            if let Some(style) = program.directive {
                match style {
                    DirectiveStyle::Global => {
                        formatted.push_str("global ");
                        formatted.push_str(program.entry.as_str());
                        formatted.push('\n');
                    }
                    DirectiveStyle::Globl => {
                        formatted.push_str(".globl ");
                        formatted.push_str(program.entry.as_str());
                        formatted.push('\n');
                    }
                }
            }
            formatted.push_str(program.entry.as_str());
            formatted.push_str(":\n");
            for instruction in &program.instructions {
                match instruction {
                    InstructionLine::Mov { dst, src } => {
                        format_instruction(&mut formatted, "mov", *dst, src);
                    }
                    InstructionLine::Add { dst, src } => {
                        format_instruction(&mut formatted, "add", *dst, src);
                    }
                    InstructionLine::Sub { dst, src } => {
                        format_instruction(&mut formatted, "sub", *dst, src);
                    }
                    InstructionLine::Imul { dst, src } => {
                        format_instruction(&mut formatted, "imul", *dst, src);
                    }
                    InstructionLine::Ret => formatted.push_str("  ret\n"),
                }
            }
            formatted
        }
        Err(_) => source.trim().to_owned() + "\n",
    }
}

fn format_instruction(output: &mut String, op: &str, dst: Register, src: &Operand) {
    output.push_str("  ");
    output.push_str(op);
    output.push(' ');
    output.push_str(dst.as_str());
    output.push_str(", ");
    match src {
        Operand::Immediate(value) => output.push_str(&value.to_string()),
        Operand::Register(register) => output.push_str(register.as_str()),
    }
    output.push('\n');
}

fn parse(source: &str) -> Result<ParsedProgram, Vec<Diagnostic>> {
    let mut directive = None;
    let mut declared_entry = None;
    let mut entry = None;
    let mut instructions = Vec::new();
    let mut initialized = RegisterState::default();
    let mut saw_ret = false;
    let mut offset = 0;

    for raw_line in source.split_inclusive('\n') {
        let line_start = offset;
        offset += raw_line.len();
        let Some((trimmed, span)) = trim_line(raw_line, line_start) else {
            continue;
        };

        if saw_ret {
            return Err(vec![Diagnostic::error(
                "instructions after ret are not supported",
                Some(span),
            )]);
        }

        let lower = trimmed.to_ascii_lowercase();

        if lower.ends_with(':') {
            if !instructions.is_empty() || entry.is_some() {
                return Err(vec![Diagnostic::error(
                    "only one entry label is supported",
                    Some(span),
                )]);
            }
            let parsed_entry = parse_label(&lower, span.clone())?;
            if let Some(declared_entry) = declared_entry {
                if declared_entry != parsed_entry {
                    return Err(vec![Diagnostic::error(
                        "global directive must match the entry label",
                        Some(span),
                    )]);
                }
            }
            entry = Some(parsed_entry);
            continue;
        }

        if lower.starts_with("global ") || lower.starts_with(".globl ") {
            if directive.is_some() {
                return Err(vec![Diagnostic::error(
                    "only one global directive is supported",
                    Some(span),
                )]);
            }
            if entry.is_some() || !instructions.is_empty() {
                return Err(vec![Diagnostic::error(
                    "global directive must appear before the entry label",
                    Some(span),
                )]);
            }
            let (style, parsed_declared_entry) = parse_directive(&lower, span.clone())?;
            directive = Some(style);
            declared_entry = Some(parsed_declared_entry);
            continue;
        }

        if entry.is_none() {
            return Err(vec![Diagnostic::error(
                "expected main: or run: label before instructions",
                Some(span),
            )]);
        }

        let instruction = parse_instruction(trimmed, span.clone())?;
        match instruction {
            InstructionLine::Mov { dst, ref src } => {
                if let Operand::Register(src_register) = src {
                    if !initialized.is_initialized(*src_register) {
                        return Err(vec![Diagnostic::error(
                            format!("{} must be initialized before use", src_register.as_str()),
                            Some(span),
                        )]);
                    }
                }
                initialized.mark_initialized(dst);
            }
            InstructionLine::Add { dst, ref src }
            | InstructionLine::Sub { dst, ref src }
            | InstructionLine::Imul { dst, ref src } => {
                if !initialized.is_initialized(dst) {
                    return Err(vec![Diagnostic::error(
                        format!(
                            "{} must be initialized with mov before arithmetic",
                            dst.as_str()
                        ),
                        Some(span),
                    )]);
                }
                if let Operand::Register(src_register) = src {
                    if !initialized.is_initialized(*src_register) {
                        return Err(vec![Diagnostic::error(
                            format!("{} must be initialized before use", src_register.as_str()),
                            Some(span),
                        )]);
                    }
                }
            }
            InstructionLine::Ret => {
                if !initialized.is_initialized(Register::Eax) {
                    return Err(vec![Diagnostic::error(
                        "eax must be initialized with mov before ret",
                        Some(span),
                    )]);
                }
                saw_ret = true;
            }
        }

        instructions.push(instruction);
    }

    let entry = entry.ok_or_else(|| {
        vec![Diagnostic::error(
            "expected one main: or run: entry label",
            Some(Span {
                start: 0,
                end: source.len().min(1),
            }),
        )]
    })?;

    if instructions.is_empty() {
        return Err(vec![Diagnostic::error(
            "expected at least one instruction after the entry label",
            Some(Span {
                start: 0,
                end: source.len().min(1),
            }),
        )]);
    }

    if !saw_ret {
        return Err(vec![Diagnostic::error(
            "expected ret at the end of the entry label body",
            Some(Span {
                start: 0,
                end: source.len().min(1),
            }),
        )]);
    }

    Ok(ParsedProgram {
        directive,
        entry,
        instructions,
    })
}

#[derive(Debug, Default)]
struct RegisterState {
    eax: bool,
    ebx: bool,
}

impl RegisterState {
    fn is_initialized(&self, register: Register) -> bool {
        match register {
            Register::Eax => self.eax,
            Register::Ebx => self.ebx,
        }
    }

    fn mark_initialized(&mut self, register: Register) {
        match register {
            Register::Eax => self.eax = true,
            Register::Ebx => self.ebx = true,
        }
    }
}

fn trim_line(line: &str, line_start: usize) -> Option<(&str, Span)> {
    let content_end = line
        .char_indices()
        .find_map(|(index, ch)| (ch == ';' || ch == '#').then_some(index))
        .unwrap_or(line.len());
    let content = &line[..content_end];
    let start = content.find(|ch: char| !ch.is_whitespace())?;
    let end = content
        .trim_end_matches(|ch: char| ch.is_whitespace())
        .len();
    if start >= end {
        return None;
    }
    Some((
        &content[start..end],
        Span {
            start: line_start + start,
            end: line_start + end,
        },
    ))
}

fn parse_directive(
    text: &str,
    span: Span,
) -> Result<(DirectiveStyle, EntryLabel), Vec<Diagnostic>> {
    let mut parts = text.split_whitespace();
    let Some(name) = parts.next() else {
        return Err(vec![Diagnostic::error(
            "expected global directive",
            Some(span),
        )]);
    };
    let Some(symbol) = parts.next() else {
        return Err(vec![Diagnostic::error(
            "expected entry symbol after global directive",
            Some(span),
        )]);
    };
    if parts.next().is_some() {
        return Err(vec![Diagnostic::error(
            "global directive only supports one entry symbol",
            Some(span),
        )]);
    }
    let style = match name {
        "global" => DirectiveStyle::Global,
        ".globl" => DirectiveStyle::Globl,
        _ => {
            return Err(vec![Diagnostic::error(
                format!("unsupported directive '{name}'"),
                Some(span),
            )]);
        }
    };
    let entry = parse_entry_name(symbol, span.clone())?;
    Ok((style, entry))
}

fn parse_label(text: &str, span: Span) -> Result<EntryLabel, Vec<Diagnostic>> {
    let Some(name) = text.strip_suffix(':') else {
        return Err(vec![Diagnostic::error(
            "expected label ending with ':'",
            Some(span),
        )]);
    };
    parse_entry_name(name.trim(), span)
}

fn parse_entry_name(text: &str, span: Span) -> Result<EntryLabel, Vec<Diagnostic>> {
    match text {
        "main" => Ok(EntryLabel::Main),
        "run" => Ok(EntryLabel::Run),
        _ => Err(vec![Diagnostic::error(
            format!("unsupported entry label '{text}'"),
            Some(span),
        )]),
    }
}

fn parse_instruction(text: &str, span: Span) -> Result<InstructionLine, Vec<Diagnostic>> {
    if text.eq_ignore_ascii_case("ret") {
        return Ok(InstructionLine::Ret);
    }

    let Some((op, rest)) = text.split_once(char::is_whitespace) else {
        return Err(vec![Diagnostic::error(
            format!("unsupported instruction '{text}'"),
            Some(span),
        )]);
    };
    let op = op.to_ascii_lowercase();
    let operands = rest.trim();
    let Some((register, source)) = operands.split_once(',') else {
        return Err(vec![Diagnostic::error(
            "expected operands in the form 'reg, operand'",
            Some(span),
        )]);
    };
    if source.contains(',') {
        return Err(vec![Diagnostic::error(
            "only one source operand is supported",
            Some(span),
        )]);
    }

    let dst = parse_register(register.trim(), span.clone())?;
    let src = parse_operand(source.trim(), span.clone())?;

    match op.as_str() {
        "mov" => Ok(InstructionLine::Mov { dst, src }),
        "add" => Ok(InstructionLine::Add { dst, src }),
        "sub" => Ok(InstructionLine::Sub { dst, src }),
        "imul" => Ok(InstructionLine::Imul { dst, src }),
        _ => Err(vec![Diagnostic::error(
            format!("unsupported instruction '{op}'"),
            Some(span),
        )]),
    }
}

fn parse_operand(text: &str, span: Span) -> Result<Operand, Vec<Diagnostic>> {
    match text.to_ascii_lowercase().as_str() {
        "eax" => Ok(Operand::Register(Register::Eax)),
        "ebx" => Ok(Operand::Register(Register::Ebx)),
        _ if text.chars().any(|ch| ch.is_ascii_alphabetic()) => {
            parse_register(text, span).map(Operand::Register)
        }
        _ => parse_immediate(text, span).map(Operand::Immediate),
    }
}

fn parse_register(text: &str, span: Span) -> Result<Register, Vec<Diagnostic>> {
    match text.to_ascii_lowercase().as_str() {
        "eax" => Ok(Register::Eax),
        "ebx" => Ok(Register::Ebx),
        _ => Err(vec![Diagnostic::error(
            "only eax and ebx are supported in the current Assembly slice",
            Some(span),
        )]),
    }
}

fn parse_immediate(text: &str, span: Span) -> Result<i32, Vec<Diagnostic>> {
    text.parse::<i32>().map_err(|_| {
        vec![Diagnostic::error(
            "immediate value must be a signed 32-bit decimal integer",
            Some(span),
        )]
    })
}

fn emit_wasm(instructions: &[InstructionLine]) -> Vec<u8> {
    let mut module = Module::new();

    let mut types = TypeSection::new();
    types.ty().function([], [ValType::I32]);
    module.section(&types);

    let mut functions = FunctionSection::new();
    functions.function(0);
    module.section(&functions);

    let mut exports = ExportSection::new();
    exports.export("run", ExportKind::Func, 0);
    module.section(&exports);

    let mut code = CodeSection::new();
    let mut function = Function::new([(2, ValType::I32)]);

    for instruction in instructions {
        match instruction {
            InstructionLine::Mov { dst, src } => {
                emit_operand(&mut function, src);
                function.instruction(&Instruction::LocalSet(dst.local_index()));
            }
            InstructionLine::Add { dst, src } => {
                function.instruction(&Instruction::LocalGet(dst.local_index()));
                emit_operand(&mut function, src);
                function.instruction(&Instruction::I32Add);
                function.instruction(&Instruction::LocalSet(dst.local_index()));
            }
            InstructionLine::Sub { dst, src } => {
                function.instruction(&Instruction::LocalGet(dst.local_index()));
                emit_operand(&mut function, src);
                function.instruction(&Instruction::I32Sub);
                function.instruction(&Instruction::LocalSet(dst.local_index()));
            }
            InstructionLine::Imul { dst, src } => {
                function.instruction(&Instruction::LocalGet(dst.local_index()));
                emit_operand(&mut function, src);
                function.instruction(&Instruction::I32Mul);
                function.instruction(&Instruction::LocalSet(dst.local_index()));
            }
            InstructionLine::Ret => {
                function.instruction(&Instruction::LocalGet(Register::Eax.local_index()));
                function.instruction(&Instruction::Return);
            }
        }
    }

    function.instruction(&Instruction::End);
    code.function(&function);
    module.section(&code);

    module.finish()
}

fn emit_operand(function: &mut Function, operand: &Operand) {
    match operand {
        Operand::Immediate(value) => {
            function.instruction(&Instruction::I32Const(*value));
        }
        Operand::Register(register) => {
            function.instruction(&Instruction::LocalGet(register.local_index()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use language_core::Severity;
    use wasmparser::{Operator, Parser, Payload};

    #[test]
    fn compiles_global_main_to_valid_wasm() {
        let output = compile(".globl main\nmain:\n  mov eax, 42\n  ret\n").expect("compile");
        wasmparser::Validator::new()
            .validate_all(&output.wasm)
            .expect("valid wasm");
        assert_eq!(output.diagnostics, Vec::new());
        assert_eq!(output.metadata.instructions, 2);
        assert!(exports_run(&output.wasm));
    }

    #[test]
    fn accepts_run_label_and_immediate_arithmetic() {
        let output =
            compile("run:\n  mov eax, 10\n  add eax, 5\n  imul eax, 3\n  sub eax, 2\n  ret\n")
                .expect("compile");
        assert_eq!(output.metadata.instructions, 5);
    }

    #[test]
    fn accepts_ebx_register_moves_and_arithmetic() {
        let output = compile(
            "main:\n  mov eax, 10\n  mov ebx, 5\n  add eax, ebx\n  imul ebx, 3\n  sub eax, ebx\n  mov eax, ebx\n  ret\n",
        )
        .expect("compile");
        wasmparser::Validator::new()
            .validate_all(&output.wasm)
            .expect("valid wasm");
        assert_eq!(output.metadata.instructions, 7);
    }

    #[test]
    fn emits_cross_register_sub_in_source_order() {
        let output = compile("main:\n  mov eax, 10\n  mov ebx, 3\n  sub eax, ebx\n  ret\n")
            .expect("compile");
        let ops = function_operator_names(&output.wasm);
        let sub_position = ops
            .iter()
            .position(|op| op == "i32.sub")
            .expect("sub operator");
        assert_eq!(
            &ops[sub_position - 2..=sub_position + 1],
            ["local.get 0", "local.get 1", "i32.sub", "local.set 0"]
        );
        assert!(ops.contains(&"local.get 0".to_owned()));
        assert!(ops.contains(&"local.get 1".to_owned()));
    }

    #[test]
    fn accepts_self_source_arithmetic() {
        compile("main:\n  mov eax, 5\n  add eax, eax\n  ret\n").expect("compile");
    }

    #[test]
    fn ret_still_returns_eax_after_ebx_work() {
        let output =
            compile("main:\n  mov ebx, 42\n  mov eax, 0\n  add ebx, 1\n  ret\n").expect("compile");
        let ops = function_operator_names(&output.wasm);
        let return_position = ops
            .iter()
            .position(|op| op == "return")
            .expect("return operator");
        assert_eq!(ops[return_position - 1], "local.get 0");
    }

    #[test]
    fn accepts_comments_with_register_operands() {
        compile(
            "main:\n  mov eax, 10 ; initialize result\n  mov ebx, 2 # initialize rhs\n  imul eax, ebx ; multiply\n  ret\n",
        )
        .expect("compile");
    }

    #[test]
    fn reports_uninitialized_eax() {
        let diagnostics = lint("main:\n  add eax, 1\n  ret\n");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0]
            .message
            .contains("eax must be initialized with mov before arithmetic"));
    }

    #[test]
    fn reports_uninitialized_source_register() {
        let diagnostics = lint("main:\n  mov eax, ebx\n  ret\n");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0]
            .message
            .contains("ebx must be initialized before use"));
    }

    #[test]
    fn reports_uninitialized_ebx_arithmetic() {
        let diagnostics = lint("main:\n  add ebx, 1\n  mov eax, ebx\n  ret\n");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0]
            .message
            .contains("ebx must be initialized with mov before arithmetic"));
    }

    #[test]
    fn rejects_unsupported_registers() {
        let diagnostics = lint("main:\n  mov ecx, 1\n  ret\n");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("only eax and ebx"));
    }

    #[test]
    fn rejects_unsupported_source_registers() {
        let diagnostics = lint("main:\n  mov eax, ecx\n  ret\n");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("only eax and ebx"));
    }

    #[test]
    fn rejects_unsupported_directives() {
        let diagnostics = lint("section .text\nmain:\n  mov eax, 1\n  ret\n");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("expected main"));
    }

    #[test]
    fn formats_supported_programs() {
        assert_eq!(
            format(
                "global MAIN\nMAIN:\nmov EBX, +40 ; keep going\nmov EAX, ebx\nadd eax, 2\nret\n"
            ),
            "global main\nmain:\n  mov ebx, 40\n  mov eax, ebx\n  add eax, 2\n  ret\n"
        );
    }

    #[test]
    fn language_info_examples_compile() {
        let info = language_info();
        assert_eq!(info.id, "assembly");
        assert!(!info.docs.examples.is_empty());
        serde_json::to_string(&info).expect("language info serializes");

        for example in examples() {
            compile(&example.source).expect("example compiles");
        }
    }

    fn exports_run(wasm: &[u8]) -> bool {
        for payload in Parser::new(0).parse_all(wasm) {
            let Ok(Payload::ExportSection(reader)) = payload else {
                continue;
            };
            for export in reader {
                let export = export.expect("export");
                if export.name == "run" {
                    return true;
                }
            }
        }
        false
    }

    fn function_operator_names(wasm: &[u8]) -> Vec<String> {
        let mut names = Vec::new();
        for payload in Parser::new(0).parse_all(wasm) {
            let Ok(Payload::CodeSectionEntry(body)) = payload else {
                continue;
            };
            let mut operators = body.get_operators_reader().expect("operators");
            while !operators.eof() {
                let operator = operators.read().expect("operator");
                let name = match operator {
                    Operator::I32Const { value } => format!("i32.const {value}"),
                    Operator::LocalGet { local_index } => format!("local.get {local_index}"),
                    Operator::LocalSet { local_index } => format!("local.set {local_index}"),
                    Operator::I32Add => "i32.add".to_owned(),
                    Operator::I32Sub => "i32.sub".to_owned(),
                    Operator::I32Mul => "i32.mul".to_owned(),
                    Operator::Return => "return".to_owned(),
                    Operator::End => "end".to_owned(),
                    _ => continue,
                };
                names.push(name);
            }
        }
        names
    }
}
