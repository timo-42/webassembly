use language_core::{
    CompileMetadata, CompileOutput, Diagnostic, LanguageDocs, LanguageExample, LanguageFeature,
    LanguageInfo, LanguageLimitation, LanguageRuntimeContract, LimitationCategory,
    LimitationStatus, RuntimeExport, Span,
};
use wasm_encoder::{
    CodeSection, ExportKind, ExportSection, Function, FunctionSection, Instruction, Module,
    TypeSection, ValType,
};

#[derive(Debug, Clone, PartialEq, Eq)]
enum TokenKind {
    Int,
    Return,
    Ident(String),
    Number(i32),
    LParen,
    RParen,
    LBrace,
    RBrace,
    Semicolon,
    Plus,
    Minus,
    Star,
    Slash,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Token {
    kind: TokenKind,
    span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Expr {
    Number(i32),
    UnaryMinus(Box<Expr>),
    Binary {
        op: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
}

pub fn language_info() -> LanguageInfo {
    LanguageInfo {
        id: "c".to_owned(),
        name: "C".to_owned(),
        extensions: vec!["c".to_owned()],
        capabilities: vec!["compile".to_owned(), "format".to_owned(), "lint".to_owned()],
        docs: language_docs(),
    }
}

pub fn examples() -> Vec<LanguageExample> {
    vec![
        LanguageExample {
            id: "return-42".to_owned(),
            title: "Return 42".to_owned(),
            description: "A minimal C entry point returning an integer exit code.".to_owned(),
            source: "int main(void) {\n  return 42;\n}\n".to_owned(),
            stdin: String::new(),
            expected_stdout: "42".to_owned(),
        },
        LanguageExample {
            id: "arithmetic".to_owned(),
            title: "Integer arithmetic".to_owned(),
            description: "Uses C-style operator precedence for 32-bit integer expressions."
                .to_owned(),
            source: "int main() {\n  return 5 + 6 * 7;\n}\n".to_owned(),
            stdin: String::new(),
            expected_stdout: "47".to_owned(),
        },
    ]
}

fn language_docs() -> LanguageDocs {
    LanguageDocs {
        summary: "A first-pass C-to-WebAssembly compiler for one-file integer return programs."
            .to_owned(),
        description: "Compiles a deliberately small C subset directly into a WebAssembly binary. The first slice supports an int main function with a single return statement and signed 32-bit integer arithmetic, giving the project a real popular compiled language to expand in later passes."
            .to_owned(),
        features: vec![
            LanguageFeature {
                title: "C entry point".to_owned(),
                description: "Accepts int main() or int main(void) with one return statement.".to_owned(),
            },
            LanguageFeature {
                title: "Integer expressions".to_owned(),
                description: "Supports decimal i32 literals, parentheses, unary minus, and + - * / operators.".to_owned(),
            },
            LanguageFeature {
                title: "Exit-code runtime".to_owned(),
                description: "Generated modules export run(), which returns main's integer result.".to_owned(),
            },
        ],
        limitations: vec![
            LanguageLimitation {
                category: LimitationCategory::Syntax,
                status: LimitationStatus::Partial,
                title: "Single return statement".to_owned(),
                description: "Only int main with one return expression is accepted.".to_owned(),
                full_language_behavior: "C supports declarations, control flow, multiple functions, types, initializers, and translation units.".to_owned(),
                workaround: "Keep examples to one return expression until the next C feature pass adds statements and locals.".to_owned(),
            },
            LanguageLimitation {
                category: LimitationCategory::Types,
                status: LimitationStatus::Partial,
                title: "Only signed 32-bit int".to_owned(),
                description: "All expression values are compiled as WebAssembly i32 operations.".to_owned(),
                full_language_behavior: "C integer semantics include several widths, signedness rules, promotions, and implementation-defined behavior.".to_owned(),
                workaround: "Use small integer examples that fit signed 32-bit arithmetic.".to_owned(),
            },
            LanguageLimitation {
                category: LimitationCategory::StandardLibrary,
                status: LimitationStatus::Unsupported,
                title: "No preprocessor or libc".to_owned(),
                description: "Includes, macros, printf, and other library calls are not implemented yet.".to_owned(),
                full_language_behavior: "Practical C compilation normally includes preprocessing, headers, object files, and linked libraries.".to_owned(),
                workaround: "Use pure return-value examples for now.".to_owned(),
            },
        ],
        examples: examples(),
        runtime: LanguageRuntimeContract {
            description: "Generated modules export a run function that evaluates main and returns its i32 result.".to_owned(),
            exports: vec![RuntimeExport {
                name: "run".to_owned(),
                signature: "() -> i32".to_owned(),
                description: "Runs main and returns its integer result.".to_owned(),
            }],
            input: "No stdin is read in the current C subset.".to_owned(),
            output: "The JavaScript adapter reports run() as an exitCode number.".to_owned(),
        },
    }
}

pub fn compile(source: &str) -> Result<CompileOutput, Vec<Diagnostic>> {
    let expr = parse(source)?;
    let wasm = emit_wasm(&expr);
    Ok(CompileOutput {
        metadata: CompileMetadata {
            wasm_bytes: wasm.len(),
            instructions: count_expr_nodes(&expr),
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
        Ok(expr) => format!(
            "int main(void) {{\n  return {};\n}}\n",
            format_expr(&expr, 0)
        ),
        Err(_) => source.trim().to_owned() + "\n",
    }
}

fn parse(source: &str) -> Result<Expr, Vec<Diagnostic>> {
    let tokens = tokenize(source)?;
    let mut parser = Parser { tokens, index: 0 };
    let expr = parser.parse_program()?;
    if let Some(token) = parser.peek() {
        return Err(vec![Diagnostic::error(
            "unexpected tokens after end of main function",
            Some(token.span.clone()),
        )]);
    }
    Ok(expr)
}

fn tokenize(source: &str) -> Result<Vec<Token>, Vec<Diagnostic>> {
    let mut tokens = Vec::new();
    let mut chars = source.char_indices().peekable();

    while let Some((offset, ch)) = chars.next() {
        if ch.is_whitespace() {
            continue;
        }

        let kind = match ch {
            '(' => TokenKind::LParen,
            ')' => TokenKind::RParen,
            '{' => TokenKind::LBrace,
            '}' => TokenKind::RBrace,
            ';' => TokenKind::Semicolon,
            '+' => TokenKind::Plus,
            '-' => TokenKind::Minus,
            '*' => TokenKind::Star,
            '/' => TokenKind::Slash,
            '0'..='9' => {
                let mut end = offset + ch.len_utf8();
                while let Some((next_offset, next_ch)) = chars.peek().copied() {
                    if !next_ch.is_ascii_digit() {
                        break;
                    }
                    chars.next();
                    end = next_offset + next_ch.len_utf8();
                }
                let text = &source[offset..end];
                let value = text.parse::<i32>().map_err(|_| {
                    vec![Diagnostic::error(
                        "integer literal is outside the signed 32-bit range",
                        Some(Span { start: offset, end }),
                    )]
                })?;
                tokens.push(Token {
                    kind: TokenKind::Number(value),
                    span: Span { start: offset, end },
                });
                continue;
            }
            'A'..='Z' | 'a'..='z' | '_' => {
                let mut end = offset + ch.len_utf8();
                while let Some((next_offset, next_ch)) = chars.peek().copied() {
                    if !(next_ch.is_ascii_alphanumeric() || next_ch == '_') {
                        break;
                    }
                    chars.next();
                    end = next_offset + next_ch.len_utf8();
                }
                match &source[offset..end] {
                    "int" => TokenKind::Int,
                    "return" => TokenKind::Return,
                    value => TokenKind::Ident(value.to_owned()),
                }
            }
            _ => {
                return Err(vec![Diagnostic::error(
                    format!("unexpected character '{ch}'"),
                    Some(Span::point(offset)),
                )]);
            }
        };

        tokens.push(Token {
            kind,
            span: Span {
                start: offset,
                end: offset + ch.len_utf8(),
            },
        });
    }

    Ok(tokens)
}

struct Parser {
    tokens: Vec<Token>,
    index: usize,
}

impl Parser {
    fn parse_program(&mut self) -> Result<Expr, Vec<Diagnostic>> {
        self.expect(TokenKind::Int, "expected 'int' before main")?;
        self.expect_ident("main")?;
        self.expect(TokenKind::LParen, "expected '(' after main")?;
        if self.matches(&TokenKind::Int) {
            return Err(vec![Diagnostic::error(
                "main parameters are not supported yet; use main(void) or main()",
                self.previous_span(),
            )]);
        }
        if let Some(Token {
            kind: TokenKind::Ident(name),
            ..
        }) = self.peek()
        {
            if name == "void" {
                self.index += 1;
            }
        }
        self.expect(TokenKind::RParen, "expected ')' after main parameters")?;
        self.expect(TokenKind::LBrace, "expected '{' before function body")?;
        self.expect(TokenKind::Return, "expected 'return' statement")?;
        let expr = self.parse_expr()?;
        self.expect(TokenKind::Semicolon, "expected ';' after return expression")?;
        self.expect(TokenKind::RBrace, "expected '}' after function body")?;
        Ok(expr)
    }

    fn parse_expr(&mut self) -> Result<Expr, Vec<Diagnostic>> {
        self.parse_additive()
    }

    fn parse_additive(&mut self) -> Result<Expr, Vec<Diagnostic>> {
        let mut expr = self.parse_multiplicative()?;
        loop {
            let op = if self.matches(&TokenKind::Plus) {
                BinaryOp::Add
            } else if self.matches(&TokenKind::Minus) {
                BinaryOp::Sub
            } else {
                return Ok(expr);
            };
            let right = self.parse_multiplicative()?;
            expr = Expr::Binary {
                op,
                left: Box::new(expr),
                right: Box::new(right),
            };
        }
    }

    fn parse_multiplicative(&mut self) -> Result<Expr, Vec<Diagnostic>> {
        let mut expr = self.parse_unary()?;
        loop {
            let op = if self.matches(&TokenKind::Star) {
                BinaryOp::Mul
            } else if self.matches(&TokenKind::Slash) {
                BinaryOp::Div
            } else {
                return Ok(expr);
            };
            let right = self.parse_unary()?;
            expr = Expr::Binary {
                op,
                left: Box::new(expr),
                right: Box::new(right),
            };
        }
    }

    fn parse_unary(&mut self) -> Result<Expr, Vec<Diagnostic>> {
        if self.matches(&TokenKind::Minus) {
            return Ok(Expr::UnaryMinus(Box::new(self.parse_unary()?)));
        }
        if self.matches(&TokenKind::Plus) {
            return self.parse_unary();
        }
        self.parse_primary()
    }

    fn parse_primary(&mut self) -> Result<Expr, Vec<Diagnostic>> {
        if self.matches(&TokenKind::LParen) {
            let expr = self.parse_expr()?;
            self.expect(TokenKind::RParen, "expected ')' after expression")?;
            return Ok(expr);
        }
        match self.advance() {
            Some(Token {
                kind: TokenKind::Number(value),
                ..
            }) => Ok(Expr::Number(value)),
            Some(token) => Err(vec![Diagnostic::error(
                "expected integer literal or parenthesized expression",
                Some(token.span),
            )]),
            None => Err(vec![Diagnostic::error(
                "unexpected end of input",
                self.previous_span(),
            )]),
        }
    }

    fn expect(&mut self, kind: TokenKind, message: &str) -> Result<(), Vec<Diagnostic>> {
        if self.matches(&kind) {
            return Ok(());
        }
        Err(vec![Diagnostic::error(message, self.current_span())])
    }

    fn expect_ident(&mut self, expected: &str) -> Result<(), Vec<Diagnostic>> {
        match self.advance() {
            Some(Token {
                kind: TokenKind::Ident(value),
                span: _,
            }) if value == expected => Ok(()),
            Some(token) => Err(vec![Diagnostic::error(
                format!("expected function name '{expected}'"),
                Some(token.span),
            )]),
            None => Err(vec![Diagnostic::error(
                format!("expected function name '{expected}'"),
                self.previous_span(),
            )]),
        }
    }

    fn matches(&mut self, kind: &TokenKind) -> bool {
        if self.peek().is_some_and(|token| token.kind == *kind) {
            self.index += 1;
            true
        } else {
            false
        }
    }

    fn advance(&mut self) -> Option<Token> {
        let token = self.peek().cloned();
        if token.is_some() {
            self.index += 1;
        }
        token
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.index)
    }

    fn current_span(&self) -> Option<Span> {
        self.peek()
            .map(|token| token.span.clone())
            .or_else(|| self.previous_span())
    }

    fn previous_span(&self) -> Option<Span> {
        self.index
            .checked_sub(1)
            .and_then(|index| self.tokens.get(index))
            .map(|token| token.span.clone())
    }
}

fn emit_wasm(expr: &Expr) -> Vec<u8> {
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
    let mut function = Function::new([]);
    emit_expr(&mut function, expr);
    function.instruction(&Instruction::End);
    code.function(&function);
    module.section(&code);

    module.finish()
}

fn emit_expr(function: &mut Function, expr: &Expr) {
    match expr {
        Expr::Number(value) => {
            function.instruction(&Instruction::I32Const(*value));
        }
        Expr::UnaryMinus(value) => {
            function.instruction(&Instruction::I32Const(0));
            emit_expr(function, value);
            function.instruction(&Instruction::I32Sub);
        }
        Expr::Binary { op, left, right } => {
            emit_expr(function, left);
            emit_expr(function, right);
            let instruction = match op {
                BinaryOp::Add => Instruction::I32Add,
                BinaryOp::Sub => Instruction::I32Sub,
                BinaryOp::Mul => Instruction::I32Mul,
                BinaryOp::Div => Instruction::I32DivS,
            };
            function.instruction(&instruction);
        }
    }
}

fn count_expr_nodes(expr: &Expr) -> usize {
    match expr {
        Expr::Number(_) => 1,
        Expr::UnaryMinus(value) => 1 + count_expr_nodes(value),
        Expr::Binary { left, right, .. } => 1 + count_expr_nodes(left) + count_expr_nodes(right),
    }
}

fn format_expr(expr: &Expr, parent_precedence: u8) -> String {
    match expr {
        Expr::Number(value) => value.to_string(),
        Expr::UnaryMinus(value) => {
            let inner = format_expr(value, 3);
            format!("-{inner}")
        }
        Expr::Binary { op, left, right } => {
            let precedence = match op {
                BinaryOp::Add | BinaryOp::Sub => 1,
                BinaryOp::Mul | BinaryOp::Div => 2,
            };
            let symbol = match op {
                BinaryOp::Add => "+",
                BinaryOp::Sub => "-",
                BinaryOp::Mul => "*",
                BinaryOp::Div => "/",
            };
            let text = format!(
                "{} {symbol} {}",
                format_expr(left, precedence),
                format_expr(right, precedence + 1)
            );
            if precedence < parent_precedence {
                format!("({text})")
            } else {
                text
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use language_core::Severity;

    #[test]
    fn compiles_minimal_main_to_valid_wasm() {
        let output = compile("int main(void) { return 42; }").expect("compile");
        wasmparser::Validator::new()
            .validate_all(&output.wasm)
            .expect("valid wasm");
        assert_eq!(output.diagnostics, Vec::new());
        assert!(output.metadata.wasm_bytes > 0);
    }

    #[test]
    fn accepts_arithmetic_precedence() {
        let output = compile("int main() { return 5 + 6 * 7; }").expect("compile");
        assert!(output.metadata.instructions >= 5);
    }

    #[test]
    fn reports_unsupported_statements() {
        let diagnostics = lint("int main(void) { int x = 1; return x; }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
    }

    #[test]
    fn formats_supported_programs() {
        assert_eq!(
            format("int main(){return 5+6*7;}"),
            "int main(void) {\n  return 5 + 6 * 7;\n}\n"
        );
    }

    #[test]
    fn language_info_examples_compile() {
        let info = language_info();
        assert_eq!(info.id, "c");
        assert!(!info.docs.examples.is_empty());
        serde_json::to_string(&info).expect("language info serializes");

        for example in examples() {
            compile(&example.source).expect("example compiles");
        }
    }
}
