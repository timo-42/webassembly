use language_core::{
    CompileMetadata, CompileOutput, Diagnostic, LanguageDocs, LanguageExample, LanguageFeature,
    LanguageInfo, LanguageLimitation, LanguageRuntimeContract, LimitationCategory,
    LimitationStatus, RuntimeExport, Severity, Span,
};
use std::collections::{HashMap, HashSet};
use wasm_encoder::{
    BlockType, CodeSection, ConstExpr, ExportKind, ExportSection, Function, FunctionSection,
    GlobalSection, GlobalType, Instruction, MemorySection, MemoryType, Module, TypeSection,
    ValType,
};

const VAR_BASE: i32 = 0;
const OUTPUT_PTR: i32 = 1024;
const PRINT_TMP_PTR: i32 = 59_000;
const GOSUB_BASE: i32 = 60_100;
const MAX_GOSUB_DEPTH: i32 = 64;
const OUTPUT_LIMIT: i32 = 58_000;
const STATUS_OK: i32 = 0;
const STATUS_DIV_ZERO: i32 = 1;
const STATUS_INPUT: i32 = 2;
const STATUS_RETURN: i32 = 3;
const STATUS_GOSUB_OVERFLOW: i32 = 4;
const STATUS_OUTPUT_OVERFLOW: i32 = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Line {
    number: i32,
    number_span: Span,
    stmt: Stmt,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Stmt {
    Let(u8, Expr),
    Print(Vec<PrintItem>),
    Input(u8),
    If(Expr, RelOp, Expr, i32),
    Goto(i32),
    Gosub(i32),
    Return,
    End,
    Rem(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum PrintItem {
    Expr(Expr),
    String(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Expr {
    Number(i32),
    Var(u8),
    UnaryMinus(Box<Expr>),
    Binary(Box<Expr>, BinOp, Box<Expr>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RelOp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

pub fn language_info() -> LanguageInfo {
    LanguageInfo {
        id: "tinybasic".to_owned(),
        name: "Tiny BASIC".to_owned(),
        extensions: vec!["bas".to_owned(), "basic".to_owned()],
        capabilities: vec!["compile".to_owned(), "format".to_owned(), "lint".to_owned()],
        docs: language_docs(),
    }
}

pub fn examples() -> Vec<LanguageExample> {
    vec![
        LanguageExample {
            id: "arithmetic-print".to_owned(),
            title: "Arithmetic and PRINT".to_owned(),
            description: "Computes 6 * 7 and prints the result.".to_owned(),
            source: "10 PRINT 6 * 7\n20 END\n".to_owned(),
            stdin: String::new(),
            expected_stdout: "42\n".to_owned(),
        },
        LanguageExample {
            id: "input-add".to_owned(),
            title: "INPUT and variables".to_owned(),
            description: "Reads an integer into A, adds five, and prints the result.".to_owned(),
            source: "10 INPUT A\n20 PRINT A + 5\n30 END\n".to_owned(),
            stdin: "37".to_owned(),
            expected_stdout: "42\n".to_owned(),
        },
        LanguageExample {
            id: "branch-and-subroutine".to_owned(),
            title: "Branching and GOSUB".to_owned(),
            description: "Uses IF, GOSUB, RETURN, and line-number control flow.".to_owned(),
            source: "10 LET A = 1\n20 IF A = 1 THEN 50\n30 PRINT 0\n40 END\n50 GOSUB 100\n60 PRINT 42\n70 END\n100 PRINT 1\n110 RETURN\n".to_owned(),
            stdin: String::new(),
            expected_stdout: "1\n42\n".to_owned(),
        },
    ]
}

fn language_docs() -> LanguageDocs {
    LanguageDocs {
        summary: "A classic line-numbered Tiny BASIC subset that compiles directly to WebAssembly.".to_owned(),
        description: "Compiles a small, integer-only BASIC dialect into a standalone WebAssembly module. The implementation is designed for browser playgrounds: one source file, predictable diagnostics, stable formatting, and a simple byte-buffer runtime contract."
            .to_owned(),
        features: vec![
            LanguageFeature {
                title: "Classic line numbers".to_owned(),
                description: "Programs use numbered lines and control flow targets refer to those line numbers.".to_owned(),
            },
            LanguageFeature {
                title: "Integer expressions".to_owned(),
                description: "Supports i32 literals, A-Z variables, parentheses, unary minus, +, -, *, /, and %.".to_owned(),
            },
            LanguageFeature {
                title: "Core statements".to_owned(),
                description: "Supports LET, assignment, PRINT, INPUT, IF THEN, GOTO, GOSUB, RETURN, END, and REM.".to_owned(),
            },
        ],
        limitations: vec![
            LanguageLimitation {
                category: LimitationCategory::Syntax,
                status: LimitationStatus::Unsupported,
                title: "One statement per line".to_owned(),
                description: "The parser accepts exactly one statement after each line number.".to_owned(),
                full_language_behavior: "Many BASIC dialects allow multiple statements separated by colons.".to_owned(),
                workaround: "Split statements across separate numbered lines.".to_owned(),
            },
            LanguageLimitation {
                category: LimitationCategory::Types,
                status: LimitationStatus::Partial,
                title: "Integer-only variables".to_owned(),
                description: "Variables A through Z store signed 32-bit integers only.".to_owned(),
                full_language_behavior: "Full BASIC dialects commonly include floating point values and string variables.".to_owned(),
                workaround: "Use integer arithmetic and PRINT string literals for text.".to_owned(),
            },
            LanguageLimitation {
                category: LimitationCategory::Syntax,
                status: LimitationStatus::Unsupported,
                title: "No FOR/NEXT or arrays".to_owned(),
                description: "Looping is currently expressed with IF and GOTO, and arrays are not implemented.".to_owned(),
                full_language_behavior: "Larger BASIC dialects include FOR/NEXT, DIM, arrays, functions, DATA/READ, and more.".to_owned(),
                workaround: "Use variables with GOTO loops for simple iteration.".to_owned(),
            },
            LanguageLimitation {
                category: LimitationCategory::Compatibility,
                status: LimitationStatus::Intentional,
                title: "Tiny browser dialect".to_owned(),
                description: "This is not a drop-in implementation of a specific historical Tiny BASIC.".to_owned(),
                full_language_behavior: "Historical Tiny BASIC variants differ in syntax, operators, string handling, and runtime behavior.".to_owned(),
                workaround: "Treat this language as a documented subset for browser examples.".to_owned(),
            },
        ],
        examples: examples(),
        runtime: LanguageRuntimeContract {
            description: "Generated modules expose memory, run, output_ptr, status, and error_line. Input is read as ASCII integer tokens, and output is written as UTF-8 bytes.".to_owned(),
            exports: vec![
                RuntimeExport {
                    name: "memory".to_owned(),
                    signature: "WebAssembly.Memory".to_owned(),
                    description: "Linear memory for input, output, variables, and runtime state.".to_owned(),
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
                    name: "status".to_owned(),
                    signature: "() -> i32".to_owned(),
                    description: "Returns 0 for success or a runtime error code.".to_owned(),
                },
                RuntimeExport {
                    name: "error_line".to_owned(),
                    signature: "() -> i32".to_owned(),
                    description: "Returns the BASIC line number associated with a runtime error, or 0.".to_owned(),
                },
            ],
            input: "Write ASCII integer input tokens into memory and pass the pointer and byte length to run.".to_owned(),
            output: "Read run's returned byte length from output_ptr() in exported memory; status() reports runtime errors.".to_owned(),
        },
    }
}

pub fn compile(source: &str) -> Result<CompileOutput, Vec<Diagnostic>> {
    let (program, diagnostics) = parse_program(source);
    let has_errors = diagnostics
        .iter()
        .any(|diagnostic| diagnostic.severity == Severity::Error);
    if has_errors {
        return Err(diagnostics);
    }

    let lines = program.expect("program exists when there are no parse errors");
    let wasm = emit_wasm(&lines);
    Ok(CompileOutput {
        metadata: CompileMetadata {
            wasm_bytes: wasm.len(),
            instructions: lines.len(),
        },
        wasm,
        diagnostics,
    })
}

pub fn lint(source: &str) -> Vec<Diagnostic> {
    parse_program(source).1
}

pub fn format(source: &str) -> String {
    let (program, diagnostics) = parse_program(source);
    if diagnostics
        .iter()
        .any(|diagnostic| diagnostic.severity == Severity::Error)
    {
        return source.to_owned();
    }

    let Some(lines) = program else {
        return String::new();
    };

    let mut out = String::new();
    for line in lines {
        out.push_str(&line.number.to_string());
        out.push(' ');
        out.push_str(&format_stmt(&line.stmt));
        out.push('\n');
    }
    out
}

fn parse_program(source: &str) -> (Option<Vec<Line>>, Vec<Diagnostic>) {
    let mut diagnostics = Vec::new();
    let mut lines = Vec::new();
    let mut seen = HashSet::new();

    for (line_index, raw_line) in source.lines().enumerate() {
        let line_start = source
            .lines()
            .take(line_index)
            .map(|line| line.len() + 1)
            .sum::<usize>();
        let trimmed_start = raw_line.len() - raw_line.trim_start().len();
        let raw = raw_line.trim();
        if raw.is_empty() {
            continue;
        }

        let number_len = raw.chars().take_while(|ch| ch.is_ascii_digit()).count();
        if number_len == 0 {
            diagnostics.push(Diagnostic::error(
                "expected line number",
                Some(Span::point(line_start + trimmed_start)),
            ));
            continue;
        }

        let number_text = &raw[..number_len];
        let number = match number_text.parse::<i32>() {
            Ok(value) if value > 0 => value,
            _ => {
                diagnostics.push(Diagnostic::error(
                    "line number must be a positive integer",
                    Some(Span {
                        start: line_start + trimmed_start,
                        end: line_start + trimmed_start + number_len,
                    }),
                ));
                continue;
            }
        };

        if !seen.insert(number) {
            diagnostics.push(Diagnostic::error(
                format!("duplicate line number {number}"),
                Some(Span {
                    start: line_start + trimmed_start,
                    end: line_start + trimmed_start + number_len,
                }),
            ));
        }

        let rest = raw[number_len..].trim_start();
        let rest_offset = line_start + trimmed_start + number_len + raw[number_len..].len()
            - raw[number_len..].trim_start().len();
        match Parser::new(rest, rest_offset).parse_stmt() {
            Ok(stmt) => lines.push(Line {
                number,
                number_span: Span {
                    start: line_start + trimmed_start,
                    end: line_start + trimmed_start + number_len,
                },
                stmt,
            }),
            Err(diagnostic) => diagnostics.push(diagnostic),
        }
    }

    lines.sort_by_key(|line| line.number);
    let line_numbers: HashSet<i32> = lines.iter().map(|line| line.number).collect();
    let has_end = lines.iter().any(|line| matches!(line.stmt, Stmt::End));
    let has_gosub = lines.iter().any(|line| matches!(line.stmt, Stmt::Gosub(_)));

    for line in &lines {
        match line.stmt {
            Stmt::Goto(target) | Stmt::Gosub(target) | Stmt::If(_, _, _, target) => {
                if !line_numbers.contains(&target) {
                    diagnostics.push(Diagnostic::error(
                        format!("target line {target} does not exist"),
                        Some(line.number_span.clone()),
                    ));
                }
            }
            Stmt::Return if !has_gosub => diagnostics.push(Diagnostic::warning(
                "RETURN appears without any GOSUB",
                Some(line.number_span.clone()),
            )),
            _ => {}
        }
    }

    if !lines.is_empty() && !has_end {
        diagnostics.push(Diagnostic::warning(
            "program has no END statement",
            lines.first().map(|line| line.number_span.clone()),
        ));
    }

    let has_errors = diagnostics
        .iter()
        .any(|diagnostic| diagnostic.severity == Severity::Error);
    if has_errors {
        (None, diagnostics)
    } else {
        (Some(lines), diagnostics)
    }
}

struct Parser<'a> {
    input: &'a str,
    offset: usize,
}

impl<'a> Parser<'a> {
    fn new(input: &'a str, offset: usize) -> Self {
        Self { input, offset }
    }

    fn parse_stmt(mut self) -> Result<Stmt, Diagnostic> {
        self.skip_ws();
        if self.eof() {
            return Err(self.error("expected statement"));
        }

        if self.consume_keyword("REM") {
            return Ok(Stmt::Rem(self.input.trim_start().to_owned()));
        }
        if self.consume_keyword("LET") {
            let var = self.parse_var()?;
            self.expect_char('=')?;
            let expr = self.parse_expr()?;
            self.expect_end()?;
            return Ok(Stmt::Let(var, expr));
        }
        if self.consume_keyword("PRINT") {
            let mut items = Vec::new();
            loop {
                self.skip_ws();
                if self.peek() == Some('"') {
                    items.push(PrintItem::String(self.parse_string()?));
                } else {
                    items.push(PrintItem::Expr(self.parse_expr()?));
                }
                self.skip_ws();
                if self.consume_char(',') || self.consume_char(';') {
                    continue;
                }
                break;
            }
            self.expect_end()?;
            return Ok(Stmt::Print(items));
        }
        if self.consume_keyword("INPUT") {
            let var = self.parse_var()?;
            self.expect_end()?;
            return Ok(Stmt::Input(var));
        }
        if self.consume_keyword("IF") {
            let left = self.parse_expr()?;
            let op = self.parse_relop()?;
            let right = self.parse_expr()?;
            if !self.consume_keyword("THEN") {
                return Err(self.error("expected THEN"));
            }
            let target = self.parse_line_number()?;
            self.expect_end()?;
            return Ok(Stmt::If(left, op, right, target));
        }
        if self.consume_keyword("GOTO") {
            let target = self.parse_line_number()?;
            self.expect_end()?;
            return Ok(Stmt::Goto(target));
        }
        if self.consume_keyword("GOSUB") {
            let target = self.parse_line_number()?;
            self.expect_end()?;
            return Ok(Stmt::Gosub(target));
        }
        if self.consume_keyword("RETURN") {
            self.expect_end()?;
            return Ok(Stmt::Return);
        }
        if self.consume_keyword("END") {
            self.expect_end()?;
            return Ok(Stmt::End);
        }

        if matches!(self.peek(), Some(ch) if ch.is_ascii_alphabetic()) {
            let var = self.parse_var()?;
            self.expect_char('=')?;
            let expr = self.parse_expr()?;
            self.expect_end()?;
            return Ok(Stmt::Let(var, expr));
        }

        Err(self.error("unknown statement"))
    }

    fn parse_expr(&mut self) -> Result<Expr, Diagnostic> {
        let mut expr = self.parse_term()?;
        loop {
            self.skip_ws();
            let op = if self.consume_char('+') {
                BinOp::Add
            } else if self.consume_char('-') {
                BinOp::Sub
            } else {
                break;
            };
            let rhs = self.parse_term()?;
            expr = Expr::Binary(Box::new(expr), op, Box::new(rhs));
        }
        Ok(expr)
    }

    fn parse_term(&mut self) -> Result<Expr, Diagnostic> {
        let mut expr = self.parse_factor()?;
        loop {
            self.skip_ws();
            let op = if self.consume_char('*') {
                BinOp::Mul
            } else if self.consume_char('/') {
                BinOp::Div
            } else if self.consume_char('%') {
                BinOp::Rem
            } else {
                break;
            };
            let rhs = self.parse_factor()?;
            expr = Expr::Binary(Box::new(expr), op, Box::new(rhs));
        }
        Ok(expr)
    }

    fn parse_factor(&mut self) -> Result<Expr, Diagnostic> {
        self.skip_ws();
        if self.consume_char('-') {
            return Ok(Expr::UnaryMinus(Box::new(self.parse_factor()?)));
        }
        if self.consume_char('(') {
            let expr = self.parse_expr()?;
            self.expect_char(')')?;
            return Ok(expr);
        }
        if matches!(self.peek(), Some(ch) if ch.is_ascii_digit()) {
            return Ok(Expr::Number(self.parse_i32()?));
        }
        if matches!(self.peek(), Some(ch) if ch.is_ascii_alphabetic()) {
            return Ok(Expr::Var(self.parse_var()?));
        }
        Err(self.error("expected expression"))
    }

    fn parse_relop(&mut self) -> Result<RelOp, Diagnostic> {
        self.skip_ws();
        if self.consume_str("<>") {
            Ok(RelOp::Ne)
        } else if self.consume_str("<=") {
            Ok(RelOp::Le)
        } else if self.consume_str(">=") {
            Ok(RelOp::Ge)
        } else if self.consume_char('=') {
            Ok(RelOp::Eq)
        } else if self.consume_char('<') {
            Ok(RelOp::Lt)
        } else if self.consume_char('>') {
            Ok(RelOp::Gt)
        } else {
            Err(self.error("expected comparison operator"))
        }
    }

    fn parse_var(&mut self) -> Result<u8, Diagnostic> {
        self.skip_ws();
        let Some(ch) = self.peek() else {
            return Err(self.error("expected variable"));
        };
        if !ch.is_ascii_alphabetic() {
            return Err(self.error("expected variable"));
        }
        self.input = &self.input[ch.len_utf8()..];
        Ok(ch.to_ascii_uppercase() as u8 - b'A')
    }

    fn parse_line_number(&mut self) -> Result<i32, Diagnostic> {
        self.skip_ws();
        if !matches!(self.peek(), Some(ch) if ch.is_ascii_digit()) {
            return Err(self.error("expected line number"));
        }
        self.parse_i32()
    }

    fn parse_i32(&mut self) -> Result<i32, Diagnostic> {
        self.skip_ws();
        let len = self
            .input
            .chars()
            .take_while(|ch| ch.is_ascii_digit())
            .map(char::len_utf8)
            .sum();
        let text = &self.input[..len];
        self.input = &self.input[len..];
        text.parse::<i32>()
            .map_err(|_| self.error("integer literal is out of range"))
    }

    fn parse_string(&mut self) -> Result<String, Diagnostic> {
        self.expect_char('"')?;
        let Some(end) = self.input.find('"') else {
            return Err(self.error("unterminated string literal"));
        };
        let text = self.input[..end].to_owned();
        self.input = &self.input[end + 1..];
        Ok(text)
    }

    fn expect_end(&mut self) -> Result<(), Diagnostic> {
        self.skip_ws();
        if self.eof() {
            Ok(())
        } else {
            Err(self.error("unexpected trailing input"))
        }
    }

    fn expect_char(&mut self, expected: char) -> Result<(), Diagnostic> {
        self.skip_ws();
        if self.consume_char(expected) {
            Ok(())
        } else {
            Err(self.error(format!("expected '{expected}'")))
        }
    }

    fn consume_keyword(&mut self, keyword: &str) -> bool {
        self.skip_ws();
        if self.input.len() < keyword.len()
            || !self.input[..keyword.len()].eq_ignore_ascii_case(keyword)
        {
            return false;
        }
        if self.input[keyword.len()..]
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_alphanumeric())
        {
            return false;
        }
        self.input = &self.input[keyword.len()..];
        true
    }

    fn consume_str(&mut self, text: &str) -> bool {
        if self.input.starts_with(text) {
            self.input = &self.input[text.len()..];
            true
        } else {
            false
        }
    }

    fn consume_char(&mut self, expected: char) -> bool {
        if self.peek() == Some(expected) {
            self.input = &self.input[expected.len_utf8()..];
            true
        } else {
            false
        }
    }

    fn skip_ws(&mut self) {
        self.input = self.input.trim_start();
    }

    fn peek(&self) -> Option<char> {
        self.input.chars().next()
    }

    fn eof(&self) -> bool {
        self.input.is_empty()
    }

    fn error(&self, message: impl Into<String>) -> Diagnostic {
        Diagnostic::error(message, Some(Span::point(self.offset)))
    }
}

fn format_stmt(stmt: &Stmt) -> String {
    match stmt {
        Stmt::Let(var, expr) => format!("LET {} = {}", var_name(*var), format_expr(expr)),
        Stmt::Print(items) => format!(
            "PRINT {}",
            items
                .iter()
                .map(|item| match item {
                    PrintItem::Expr(expr) => format_expr(expr),
                    PrintItem::String(text) => format!("\"{text}\""),
                })
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Stmt::Input(var) => format!("INPUT {}", var_name(*var)),
        Stmt::If(left, op, right, target) => {
            format!(
                "IF {} {} {} THEN {}",
                format_expr(left),
                format_relop(*op),
                format_expr(right),
                target
            )
        }
        Stmt::Goto(target) => format!("GOTO {target}"),
        Stmt::Gosub(target) => format!("GOSUB {target}"),
        Stmt::Return => "RETURN".to_owned(),
        Stmt::End => "END".to_owned(),
        Stmt::Rem(text) => format!("REM {text}"),
    }
}

fn format_expr(expr: &Expr) -> String {
    match expr {
        Expr::Number(value) => value.to_string(),
        Expr::Var(var) => var_name(*var).to_owned(),
        Expr::UnaryMinus(expr) => format!("-{}", format_expr(expr)),
        Expr::Binary(left, op, right) => {
            format!(
                "{} {} {}",
                format_expr(left),
                format_binop(*op),
                format_expr(right)
            )
        }
    }
}

fn format_binop(op: BinOp) -> &'static str {
    match op {
        BinOp::Add => "+",
        BinOp::Sub => "-",
        BinOp::Mul => "*",
        BinOp::Div => "/",
        BinOp::Rem => "%",
    }
}

fn format_relop(op: RelOp) -> &'static str {
    match op {
        RelOp::Eq => "=",
        RelOp::Ne => "<>",
        RelOp::Lt => "<",
        RelOp::Le => "<=",
        RelOp::Gt => ">",
        RelOp::Ge => ">=",
    }
}

fn var_name(var: u8) -> &'static str {
    const NAMES: [&str; 26] = [
        "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R",
        "S", "T", "U", "V", "W", "X", "Y", "Z",
    ];
    NAMES[var as usize]
}

fn emit_wasm(lines: &[Line]) -> Vec<u8> {
    let mut module = Module::new();
    let mut types = TypeSection::new();
    let run_type = types.len();
    types
        .ty()
        .function([ValType::I32, ValType::I32], [ValType::I32]);
    let i32_getter_type = types.len();
    types.ty().function([], [ValType::I32]);
    module.section(&types);

    let mut functions = FunctionSection::new();
    functions.function(run_type);
    functions.function(i32_getter_type);
    functions.function(i32_getter_type);
    functions.function(i32_getter_type);
    module.section(&functions);

    let mut memories = MemorySection::new();
    memories.memory(MemoryType {
        minimum: 1,
        maximum: None,
        memory64: false,
        shared: false,
        page_size_log2: None,
    });
    module.section(&memories);

    let mut globals = GlobalSection::new();
    for initial in [OUTPUT_PTR, 0, 0] {
        globals.global(
            GlobalType {
                val_type: ValType::I32,
                mutable: true,
                shared: false,
            },
            &ConstExpr::i32_const(initial),
        );
    }
    module.section(&globals);

    let mut exports = ExportSection::new();
    exports.export("memory", ExportKind::Memory, 0);
    exports.export("run", ExportKind::Func, 0);
    exports.export("output_ptr", ExportKind::Func, 1);
    exports.export("status", ExportKind::Func, 2);
    exports.export("error_line", ExportKind::Func, 3);
    module.section(&exports);

    let mut code = CodeSection::new();
    code.function(&emit_run(lines));
    code.function(&emit_global_getter(0));
    code.function(&emit_global_getter(1));
    code.function(&emit_global_getter(2));
    module.section(&code);
    module.finish()
}

fn emit_run(lines: &[Line]) -> Function {
    const INPUT_PTR: u32 = 0;
    const INPUT_LEN: u32 = 1;
    const OUTPUT_LEN: u32 = 2;
    const INPUT_INDEX: u32 = 3;
    const INPUT_VALUE: u32 = 4;
    const GOSUB_DEPTH: u32 = 5;
    const PC: u32 = 6;
    const SCRATCH: u32 = 7;
    const PRINT_POS: u32 = 8;
    const DIGIT: u32 = 9;
    const LEFT_VALUE: u32 = 10;

    let mut function = Function::new([(9, ValType::I32)]);
    let line_to_index: HashMap<i32, i32> = lines
        .iter()
        .enumerate()
        .map(|(index, line)| (line.number, index as i32))
        .collect();

    clear_memory(&mut function, VAR_BASE, 26 * 4);
    set_global(&mut function, 1, STATUS_OK);
    set_global(&mut function, 2, 0);
    i32_const(&mut function, 0);
    function.instruction(&Instruction::LocalSet(OUTPUT_LEN));
    i32_const(&mut function, 0);
    function.instruction(&Instruction::LocalSet(INPUT_INDEX));
    i32_const(&mut function, 0);
    function.instruction(&Instruction::LocalSet(INPUT_VALUE));
    i32_const(&mut function, 0);
    function.instruction(&Instruction::LocalSet(GOSUB_DEPTH));
    i32_const(&mut function, 0);
    function.instruction(&Instruction::LocalSet(PC));

    function.instruction(&Instruction::Block(BlockType::Empty));
    function.instruction(&Instruction::Loop(BlockType::Empty));
    function.instruction(&Instruction::LocalGet(PC));
    i32_const(&mut function, lines.len() as i32);
    function.instruction(&Instruction::I32GeS);
    function.instruction(&Instruction::BrIf(1));

    function.instruction(&Instruction::LocalGet(PC));
    function.instruction(&Instruction::LocalSet(SCRATCH));

    for (index, line) in lines.iter().enumerate() {
        function.instruction(&Instruction::LocalGet(SCRATCH));
        i32_const(&mut function, index as i32);
        function.instruction(&Instruction::I32Eq);
        function.instruction(&Instruction::If(BlockType::Empty));
        emit_stmt(
            &mut function,
            line,
            &line_to_index,
            INPUT_PTR,
            INPUT_LEN,
            OUTPUT_LEN,
            INPUT_INDEX,
            INPUT_VALUE,
            GOSUB_DEPTH,
            PC,
            SCRATCH,
            PRINT_POS,
            DIGIT,
            LEFT_VALUE,
        );
        function.instruction(&Instruction::End);
    }

    function.instruction(&Instruction::Br(0));
    function.instruction(&Instruction::End);
    function.instruction(&Instruction::End);
    function.instruction(&Instruction::LocalGet(OUTPUT_LEN));
    function.instruction(&Instruction::End);
    function
}

#[allow(clippy::too_many_arguments)]
fn emit_stmt(
    function: &mut Function,
    line: &Line,
    line_to_index: &HashMap<i32, i32>,
    input_ptr: u32,
    input_len: u32,
    output_len: u32,
    input_index: u32,
    input_value: u32,
    gosub_depth: u32,
    pc: u32,
    scratch: u32,
    print_pos: u32,
    digit: u32,
    left_value: u32,
) {
    match &line.stmt {
        Stmt::Let(var, expr) => {
            emit_expr(function, expr, line.number, scratch, left_value);
            store_var(function, *var);
            increment_pc(function, pc);
        }
        Stmt::Print(items) => {
            for item in items {
                match item {
                    PrintItem::Expr(expr) => {
                        emit_expr(function, expr, line.number, scratch, left_value);
                        function.instruction(&Instruction::LocalSet(scratch));
                        function.instruction(&Instruction::GlobalGet(1));
                        function.instruction(&Instruction::I32Eqz);
                        function.instruction(&Instruction::If(BlockType::Empty));
                        function.instruction(&Instruction::LocalGet(scratch));
                        emit_print_i32(
                            function,
                            output_len,
                            scratch,
                            print_pos,
                            digit,
                            line.number,
                        );
                        function.instruction(&Instruction::End);
                    }
                    PrintItem::String(text) => {
                        for byte in text.bytes() {
                            emit_output_byte(function, output_len, byte as i32, line.number);
                        }
                    }
                }
            }
            function.instruction(&Instruction::GlobalGet(1));
            function.instruction(&Instruction::I32Eqz);
            function.instruction(&Instruction::If(BlockType::Empty));
            emit_output_byte(function, output_len, b'\n' as i32, line.number);
            function.instruction(&Instruction::End);
            increment_pc(function, pc);
        }
        Stmt::Input(var) => {
            emit_read_input_i32(
                function,
                input_ptr,
                input_len,
                input_index,
                input_value,
                line.number,
            );
            function.instruction(&Instruction::LocalGet(input_value));
            store_var(function, *var);
            increment_pc(function, pc);
        }
        Stmt::If(left, op, right, target) => {
            emit_expr(function, left, line.number, scratch, left_value);
            emit_expr(function, right, line.number, scratch, left_value);
            emit_relop(function, *op);
            function.instruction(&Instruction::If(BlockType::Empty));
            set_pc(function, pc, line_to_index[target]);
            function.instruction(&Instruction::Else);
            increment_pc(function, pc);
            function.instruction(&Instruction::End);
        }
        Stmt::Goto(target) => set_pc(function, pc, line_to_index[target]),
        Stmt::Gosub(target) => {
            function.instruction(&Instruction::LocalGet(gosub_depth));
            i32_const(function, MAX_GOSUB_DEPTH);
            function.instruction(&Instruction::I32GeS);
            function.instruction(&Instruction::If(BlockType::Empty));
            set_error(function, STATUS_GOSUB_OVERFLOW, line.number);
            set_pc(function, pc, i32::MAX);
            function.instruction(&Instruction::Else);
            i32_const(function, GOSUB_BASE);
            function.instruction(&Instruction::LocalGet(gosub_depth));
            i32_const(function, 4);
            function.instruction(&Instruction::I32Mul);
            function.instruction(&Instruction::I32Add);
            i32_const(function, line_to_index[&line.number] + 1);
            store_i32(function);
            function.instruction(&Instruction::LocalGet(gosub_depth));
            i32_const(function, 1);
            function.instruction(&Instruction::I32Add);
            function.instruction(&Instruction::LocalSet(gosub_depth));
            set_pc(function, pc, line_to_index[target]);
            function.instruction(&Instruction::End);
        }
        Stmt::Return => {
            function.instruction(&Instruction::LocalGet(gosub_depth));
            function.instruction(&Instruction::I32Eqz);
            function.instruction(&Instruction::If(BlockType::Empty));
            set_error(function, STATUS_RETURN, line.number);
            set_pc(function, pc, i32::MAX);
            function.instruction(&Instruction::Else);
            function.instruction(&Instruction::LocalGet(gosub_depth));
            i32_const(function, 1);
            function.instruction(&Instruction::I32Sub);
            function.instruction(&Instruction::LocalSet(gosub_depth));
            i32_const(function, GOSUB_BASE);
            function.instruction(&Instruction::LocalGet(gosub_depth));
            i32_const(function, 4);
            function.instruction(&Instruction::I32Mul);
            function.instruction(&Instruction::I32Add);
            load_i32(function);
            function.instruction(&Instruction::LocalSet(pc));
            function.instruction(&Instruction::End);
        }
        Stmt::End => set_pc(function, pc, i32::MAX),
        Stmt::Rem(_) => increment_pc(function, pc),
    }
}

fn emit_expr(
    function: &mut Function,
    expr: &Expr,
    line_number: i32,
    scratch: u32,
    left_value: u32,
) {
    match expr {
        Expr::Number(value) => i32_const(function, *value),
        Expr::Var(var) => {
            i32_const(function, VAR_BASE + (*var as i32 * 4));
            load_i32(function);
        }
        Expr::UnaryMinus(expr) => {
            i32_const(function, 0);
            emit_expr(function, expr, line_number, scratch, left_value);
            function.instruction(&Instruction::I32Sub);
        }
        Expr::Binary(left, op, right) => match op {
            BinOp::Add | BinOp::Sub | BinOp::Mul => {
                emit_expr(function, left, line_number, scratch, left_value);
                emit_expr(function, right, line_number, scratch, left_value);
                match op {
                    BinOp::Add => function.instruction(&Instruction::I32Add),
                    BinOp::Sub => function.instruction(&Instruction::I32Sub),
                    BinOp::Mul => function.instruction(&Instruction::I32Mul),
                    _ => unreachable!(),
                };
            }
            BinOp::Div | BinOp::Rem => {
                emit_expr(function, left, line_number, scratch, left_value);
                function.instruction(&Instruction::LocalSet(left_value));
                emit_expr(function, right, line_number, scratch, left_value);
                function.instruction(&Instruction::LocalSet(scratch));
                function.instruction(&Instruction::LocalGet(scratch));
                function.instruction(&Instruction::I32Eqz);
                function.instruction(&Instruction::If(BlockType::Result(ValType::I32)));
                set_error(function, STATUS_DIV_ZERO, line_number);
                i32_const(function, 0);
                function.instruction(&Instruction::Else);
                function.instruction(&Instruction::LocalGet(left_value));
                function.instruction(&Instruction::LocalGet(scratch));
                match op {
                    BinOp::Div => function.instruction(&Instruction::I32DivS),
                    BinOp::Rem => function.instruction(&Instruction::I32RemS),
                    _ => unreachable!(),
                };
                function.instruction(&Instruction::End);
            }
        },
    }
}

fn emit_relop(function: &mut Function, op: RelOp) {
    match op {
        RelOp::Eq => function.instruction(&Instruction::I32Eq),
        RelOp::Ne => function.instruction(&Instruction::I32Ne),
        RelOp::Lt => function.instruction(&Instruction::I32LtS),
        RelOp::Le => function.instruction(&Instruction::I32LeS),
        RelOp::Gt => function.instruction(&Instruction::I32GtS),
        RelOp::Ge => function.instruction(&Instruction::I32GeS),
    };
}

fn emit_output_byte(function: &mut Function, output_len: u32, byte: i32, line_number: i32) {
    function.instruction(&Instruction::LocalGet(output_len));
    i32_const(function, OUTPUT_LIMIT);
    function.instruction(&Instruction::I32GeS);
    function.instruction(&Instruction::If(BlockType::Empty));
    set_error(function, STATUS_OUTPUT_OVERFLOW, line_number);
    function.instruction(&Instruction::Else);
    i32_const(function, OUTPUT_PTR);
    function.instruction(&Instruction::LocalGet(output_len));
    function.instruction(&Instruction::I32Add);
    i32_const(function, byte);
    store_i8(function);
    function.instruction(&Instruction::LocalGet(output_len));
    i32_const(function, 1);
    function.instruction(&Instruction::I32Add);
    function.instruction(&Instruction::LocalSet(output_len));
    function.instruction(&Instruction::End);
}

fn emit_print_i32(
    function: &mut Function,
    output_len: u32,
    value_local: u32,
    print_pos: u32,
    digit: u32,
    line_number: i32,
) {
    function.instruction(&Instruction::LocalSet(value_local));
    function.instruction(&Instruction::LocalGet(value_local));
    i32_const(function, 0);
    function.instruction(&Instruction::I32LtS);
    function.instruction(&Instruction::If(BlockType::Empty));
    emit_output_byte(function, output_len, b'-' as i32, line_number);
    i32_const(function, 0);
    function.instruction(&Instruction::LocalGet(value_local));
    function.instruction(&Instruction::I32Sub);
    function.instruction(&Instruction::LocalSet(value_local));
    function.instruction(&Instruction::End);

    function.instruction(&Instruction::LocalGet(value_local));
    function.instruction(&Instruction::I32Eqz);
    function.instruction(&Instruction::If(BlockType::Empty));
    emit_output_byte(function, output_len, b'0' as i32, line_number);
    function.instruction(&Instruction::Else);
    i32_const(function, 0);
    function.instruction(&Instruction::LocalSet(print_pos));

    function.instruction(&Instruction::Block(BlockType::Empty));
    function.instruction(&Instruction::Loop(BlockType::Empty));
    function.instruction(&Instruction::LocalGet(value_local));
    function.instruction(&Instruction::I32Eqz);
    function.instruction(&Instruction::BrIf(1));
    i32_const(function, PRINT_TMP_PTR);
    function.instruction(&Instruction::LocalGet(print_pos));
    function.instruction(&Instruction::I32Add);
    function.instruction(&Instruction::LocalGet(value_local));
    i32_const(function, 10);
    function.instruction(&Instruction::I32RemS);
    i32_const(function, b'0' as i32);
    function.instruction(&Instruction::I32Add);
    store_i8(function);
    function.instruction(&Instruction::LocalGet(value_local));
    i32_const(function, 10);
    function.instruction(&Instruction::I32DivS);
    function.instruction(&Instruction::LocalSet(value_local));
    function.instruction(&Instruction::LocalGet(print_pos));
    i32_const(function, 1);
    function.instruction(&Instruction::I32Add);
    function.instruction(&Instruction::LocalSet(print_pos));
    function.instruction(&Instruction::Br(0));
    function.instruction(&Instruction::End);
    function.instruction(&Instruction::End);

    function.instruction(&Instruction::Block(BlockType::Empty));
    function.instruction(&Instruction::Loop(BlockType::Empty));
    function.instruction(&Instruction::LocalGet(print_pos));
    function.instruction(&Instruction::I32Eqz);
    function.instruction(&Instruction::BrIf(1));
    function.instruction(&Instruction::LocalGet(print_pos));
    i32_const(function, 1);
    function.instruction(&Instruction::I32Sub);
    function.instruction(&Instruction::LocalSet(print_pos));
    i32_const(function, PRINT_TMP_PTR);
    function.instruction(&Instruction::LocalGet(print_pos));
    function.instruction(&Instruction::I32Add);
    load_u8(function);
    function.instruction(&Instruction::LocalSet(digit));
    emit_output_byte_from_local(function, output_len, digit, line_number);
    function.instruction(&Instruction::Br(0));
    function.instruction(&Instruction::End);
    function.instruction(&Instruction::End);
    function.instruction(&Instruction::End);
}

fn emit_output_byte_from_local(
    function: &mut Function,
    output_len: u32,
    byte_local: u32,
    line_number: i32,
) {
    function.instruction(&Instruction::LocalGet(output_len));
    i32_const(function, OUTPUT_LIMIT);
    function.instruction(&Instruction::I32GeS);
    function.instruction(&Instruction::If(BlockType::Empty));
    set_error(function, STATUS_OUTPUT_OVERFLOW, line_number);
    function.instruction(&Instruction::Else);
    i32_const(function, OUTPUT_PTR);
    function.instruction(&Instruction::LocalGet(output_len));
    function.instruction(&Instruction::I32Add);
    function.instruction(&Instruction::LocalGet(byte_local));
    store_i8(function);
    function.instruction(&Instruction::LocalGet(output_len));
    i32_const(function, 1);
    function.instruction(&Instruction::I32Add);
    function.instruction(&Instruction::LocalSet(output_len));
    function.instruction(&Instruction::End);
}

fn emit_read_input_i32(
    function: &mut Function,
    input_ptr: u32,
    input_len: u32,
    input_index: u32,
    input_value: u32,
    line_number: i32,
) {
    i32_const(function, 0);
    function.instruction(&Instruction::LocalSet(input_value));
    function.instruction(&Instruction::Block(BlockType::Empty));
    function.instruction(&Instruction::Loop(BlockType::Empty));
    function.instruction(&Instruction::LocalGet(input_index));
    function.instruction(&Instruction::LocalGet(input_len));
    function.instruction(&Instruction::I32GeS);
    function.instruction(&Instruction::BrIf(1));
    function.instruction(&Instruction::LocalGet(input_ptr));
    function.instruction(&Instruction::LocalGet(input_index));
    function.instruction(&Instruction::I32Add);
    load_u8(function);
    i32_const(function, b' ' as i32);
    function.instruction(&Instruction::I32LeS);
    function.instruction(&Instruction::I32Eqz);
    function.instruction(&Instruction::BrIf(1));
    function.instruction(&Instruction::LocalGet(input_index));
    i32_const(function, 1);
    function.instruction(&Instruction::I32Add);
    function.instruction(&Instruction::LocalSet(input_index));
    function.instruction(&Instruction::Br(0));
    function.instruction(&Instruction::End);
    function.instruction(&Instruction::End);

    function.instruction(&Instruction::LocalGet(input_index));
    function.instruction(&Instruction::LocalGet(input_len));
    function.instruction(&Instruction::I32GeS);
    function.instruction(&Instruction::If(BlockType::Empty));
    set_error(function, STATUS_INPUT, line_number);
    function.instruction(&Instruction::Else);
    function.instruction(&Instruction::Block(BlockType::Empty));
    function.instruction(&Instruction::Loop(BlockType::Empty));
    function.instruction(&Instruction::LocalGet(input_index));
    function.instruction(&Instruction::LocalGet(input_len));
    function.instruction(&Instruction::I32GeS);
    function.instruction(&Instruction::BrIf(1));
    function.instruction(&Instruction::LocalGet(input_ptr));
    function.instruction(&Instruction::LocalGet(input_index));
    function.instruction(&Instruction::I32Add);
    load_u8(function);
    function.instruction(&Instruction::LocalTee(7));
    i32_const(function, b'0' as i32);
    function.instruction(&Instruction::I32LtS);
    function.instruction(&Instruction::LocalGet(7));
    i32_const(function, b'9' as i32);
    function.instruction(&Instruction::I32GtS);
    function.instruction(&Instruction::I32Or);
    function.instruction(&Instruction::BrIf(1));
    function.instruction(&Instruction::LocalGet(input_value));
    i32_const(function, 10);
    function.instruction(&Instruction::I32Mul);
    function.instruction(&Instruction::LocalGet(7));
    i32_const(function, b'0' as i32);
    function.instruction(&Instruction::I32Sub);
    function.instruction(&Instruction::I32Add);
    function.instruction(&Instruction::LocalSet(input_value));
    function.instruction(&Instruction::LocalGet(input_index));
    i32_const(function, 1);
    function.instruction(&Instruction::I32Add);
    function.instruction(&Instruction::LocalSet(input_index));
    function.instruction(&Instruction::Br(0));
    function.instruction(&Instruction::End);
    function.instruction(&Instruction::End);
    function.instruction(&Instruction::End);
}

fn emit_global_getter(global: u32) -> Function {
    let mut function = Function::new([]);
    function.instruction(&Instruction::GlobalGet(global));
    function.instruction(&Instruction::End);
    function
}

fn clear_memory(function: &mut Function, offset: i32, len: i32) {
    i32_const(function, offset);
    i32_const(function, 0);
    i32_const(function, len);
    function.instruction(&Instruction::MemoryFill(0));
}

fn set_pc(function: &mut Function, pc: u32, value: i32) {
    i32_const(function, value);
    function.instruction(&Instruction::LocalSet(pc));
}

fn increment_pc(function: &mut Function, pc: u32) {
    function.instruction(&Instruction::LocalGet(pc));
    i32_const(function, 1);
    function.instruction(&Instruction::I32Add);
    function.instruction(&Instruction::LocalSet(pc));
}

fn set_error(function: &mut Function, status: i32, line_number: i32) {
    set_global(function, 1, status);
    set_global(function, 2, line_number);
}

fn set_global(function: &mut Function, global: u32, value: i32) {
    i32_const(function, value);
    function.instruction(&Instruction::GlobalSet(global));
}

fn store_var(function: &mut Function, var: u8) {
    function.instruction(&Instruction::LocalSet(7));
    i32_const(function, VAR_BASE + var as i32 * 4);
    function.instruction(&Instruction::LocalGet(7));
    store_i32(function);
}

fn i32_const(function: &mut Function, value: i32) {
    function.instruction(&Instruction::I32Const(value));
}

fn load_i32(function: &mut Function) {
    function.instruction(&Instruction::I32Load(wasm_encoder::MemArg {
        offset: 0,
        align: 2,
        memory_index: 0,
    }));
}

fn load_u8(function: &mut Function) {
    function.instruction(&Instruction::I32Load8U(wasm_encoder::MemArg {
        offset: 0,
        align: 0,
        memory_index: 0,
    }));
}

fn store_i32(function: &mut Function) {
    function.instruction(&Instruction::I32Store(wasm_encoder::MemArg {
        offset: 0,
        align: 2,
        memory_index: 0,
    }));
}

fn store_i8(function: &mut Function) {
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
    fn parser_accepts_classic_core() {
        let diagnostics = lint(
            r#"10 LET A = 2 + 3 * 4
20 PRINT "A=", A
30 END"#,
        );
        assert!(diagnostics
            .iter()
            .all(|diagnostic| diagnostic.severity != Severity::Error));
    }

    #[test]
    fn linter_reports_missing_target() {
        let diagnostics = lint("10 GOTO 30\n20 END\n");
        assert!(diagnostics
            .iter()
            .any(|diagnostic| diagnostic.message.contains("target line 30 does not exist")));
    }

    #[test]
    fn formatter_is_stable() {
        let first = format("10 a=1+2\n20 print \"x\",a\n30 end\n");
        let second = format(&first);
        assert_eq!(first, second);
    }

    #[test]
    fn compiler_returns_valid_wasm() {
        let output = compile("10 PRINT 42\n20 END\n").expect("valid program");
        assert!(output.wasm.starts_with(b"\0asm"));
        wasmparser::Validator::new()
            .validate_all(&output.wasm)
            .expect("valid wasm module");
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
            run_node_smoke_output(
                &output,
                &example.stdin,
                &example.expected_stdout,
                STATUS_OK,
                0,
            );
        }
    }

    #[test]
    fn generated_wasm_reports_divide_by_zero() {
        let output = compile("10 PRINT 1 / 0\n20 END\n").expect("valid program");
        run_node_smoke_output(&output, "", "", STATUS_DIV_ZERO, 10);
    }

    fn run_node_smoke_output(
        output: &CompileOutput,
        input: &str,
        expected: &str,
        status: i32,
        error_line: i32,
    ) {
        let wasm_path = std::env::temp_dir().join(format!(
            "tinybasic-runtime-{}-{}.wasm",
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
  const expectedStatus = Number(process.argv[4]);
  const expectedLine = Number(process.argv[5]);
  const { instance } = await WebAssembly.instantiate(bytes, {});
  const memory = new Uint8Array(instance.exports.memory.buffer);
  memory.set(input, 60000);
  const len = instance.exports.run(60000, input.length);
  const ptr = instance.exports.output_ptr();
  const text = Buffer.from(memory.slice(ptr, ptr + len)).toString("utf8");

  if (text !== expected) throw new Error(`output ${JSON.stringify(text)} != ${JSON.stringify(expected)}`);
  if (instance.exports.status() !== expectedStatus) throw new Error(`status ${instance.exports.status()} != ${expectedStatus}`);
  if (instance.exports.error_line() !== expectedLine) throw new Error(`line ${instance.exports.error_line()} != ${expectedLine}`);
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
            .arg(status.to_string())
            .arg(error_line.to_string())
            .status();

        let _ = std::fs::remove_file(&wasm_path);

        match result {
            Ok(status) => assert!(status.success(), "node runtime smoke test failed"),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => panic!("failed to run node: {error}"),
        }
    }
}
