use language_core::{
    CompileOutput, Diagnostic, LanguageDocs, LanguageExample, LanguageFeature, LanguageInfo,
    LanguageLimitation, LanguageRuntimeContract, LimitationCategory, LimitationStatus,
    RuntimeExport, Span,
};

#[derive(Debug, Clone, PartialEq, Eq)]
enum TokenKind {
    Pub,
    Fn,
    Return,
    Ident(String),
    Number(i32),
    LParen,
    RParen,
    LBrace,
    RBrace,
    Semicolon,
    Arrow,
    Colon,
    Plus,
    Minus,
    Star,
    Slash,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Token {
    kind: TokenKind,
    span: Span,
    text: String,
}

pub fn language_info() -> LanguageInfo {
    LanguageInfo {
        id: "rust".to_owned(),
        name: "Rust".to_owned(),
        extensions: vec!["rs".to_owned()],
        capabilities: vec!["compile".to_owned(), "format".to_owned(), "lint".to_owned()],
        docs: language_docs(),
    }
}

pub fn examples() -> Vec<LanguageExample> {
    vec![
        LanguageExample {
            id: "return-42".to_owned(),
            title: "Return 42".to_owned(),
            description: "A minimal Rust-shaped exported function returning an i32.".to_owned(),
            source: "fn main() -> i32 {\n    42\n}\n".to_owned(),
            stdin: String::new(),
            expected_stdout: "42".to_owned(),
        },
        LanguageExample {
            id: "return-statement".to_owned(),
            title: "Return statement".to_owned(),
            description: "Uses Rust comments, return, and integer expression precedence.".to_owned(),
            source: "pub fn main() -> i32 {\n    // Rust v1 keeps the body intentionally tiny.\n    return 5 + 6 * 7;\n}\n"
                .to_owned(),
            stdin: String::new(),
            expected_stdout: "47".to_owned(),
        },
    ]
}

fn language_docs() -> LanguageDocs {
    LanguageDocs {
        summary: "A first-pass Rust-to-WebAssembly compiler for one exported i32 function."
            .to_owned(),
        description: "Compiles a deliberately small Rust-shaped subset directly into a WebAssembly binary. The first slice accepts a single main or run function returning i32, with either a tail expression or a return statement."
            .to_owned(),
        features: vec![
            LanguageFeature {
                title: "Integer entry function".to_owned(),
                description: "Accepts fn main() -> i32, pub fn main() -> i32, or a run function with the same signature.".to_owned(),
            },
            LanguageFeature {
                title: "Integer expressions".to_owned(),
                description: "Supports decimal i32 literals, parentheses, unary plus/minus, and + - * / operators.".to_owned(),
            },
            LanguageFeature {
                title: "Rust comments".to_owned(),
                description: "Supports // line comments and /* block comments */ before compiling.".to_owned(),
            },
        ],
        limitations: vec![
            LanguageLimitation {
                category: LimitationCategory::Syntax,
                status: LimitationStatus::Partial,
                title: "One function item".to_owned(),
                description: "Only a single main or run function returning i32 is accepted.".to_owned(),
                full_language_behavior: "Rust supports crates, modules, use items, attributes, visibility, patterns, statements, functions, closures, traits, impls, generics, macros, async, unsafe, and much more.".to_owned(),
                workaround: "Keep examples to one run function until later Rust passes add let bindings and statements.".to_owned(),
            },
            LanguageLimitation {
                category: LimitationCategory::Types,
                status: LimitationStatus::Partial,
                title: "Only i32 arithmetic".to_owned(),
                description: "All expression values are compiled as WebAssembly i32 operations.".to_owned(),
                full_language_behavior: "Rust has strict static typing, integer widths and signedness, inference, ownership, borrowing, lifetimes, traits, and checked debug arithmetic behavior.".to_owned(),
                workaround: "Use small i32 examples and avoid overflow-sensitive behavior.".to_owned(),
            },
            LanguageLimitation {
                category: LimitationCategory::Tooling,
                status: LimitationStatus::Unsupported,
                title: "No Cargo, crates, std, or borrow checking".to_owned(),
                description: "The compiler does not implement Cargo projects, dependencies, standard library calls, ownership analysis, or borrow checking yet.".to_owned(),
                full_language_behavior: "Practical Rust compilation normally involves Cargo, crates, metadata, MIR, LLVM/codegen, panic strategy, and target-specific runtime details.".to_owned(),
                workaround: "Use pure fn main() -> i32 examples for now.".to_owned(),
            },
        ],
        examples: examples(),
        runtime: LanguageRuntimeContract {
            description: "Generated modules export a run function that evaluates the Rust subset function body and returns its i32 result. Source functions named main or run both compile to that export.".to_owned(),
            exports: vec![RuntimeExport {
                name: "run".to_owned(),
                signature: "() -> i32".to_owned(),
                description: "Runs the compiled function body and returns its i32 value.".to_owned(),
            }],
            input: "No stdin is read in the current Rust subset.".to_owned(),
            output: "The JavaScript adapter reports run() as an exitCode number.".to_owned(),
        },
    }
}

pub fn compile(source: &str) -> Result<CompileOutput, Vec<Diagnostic>> {
    let parsed = parse(source)?;
    let c_source = format!("int main(void) {{ return {}; }}", parsed.c_expr);
    cmini::compile(&c_source)
}

pub fn lint(source: &str) -> Vec<Diagnostic> {
    match compile(source) {
        Ok(output) => output.diagnostics,
        Err(diagnostics) => diagnostics,
    }
}

pub fn format(source: &str) -> String {
    match parse(source) {
        Ok(parsed) => {
            let visibility = if parsed.is_pub { "pub " } else { "" };
            format!(
                "{visibility}fn {}() -> i32 {{\n    {}\n}}\n",
                parsed.function_name, parsed.rust_expr
            )
        }
        Err(_) => source.trim().to_owned() + "\n",
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedFunction {
    is_pub: bool,
    function_name: String,
    rust_expr: String,
    c_expr: String,
}

fn parse(source: &str) -> Result<ParsedFunction, Vec<Diagnostic>> {
    let tokens = tokenize(source)?;
    let mut parser = Parser { tokens, index: 0 };
    let parsed = parser.parse_function()?;
    if let Some(token) = parser.peek() {
        return Err(vec![Diagnostic::error(
            "unexpected tokens after run function",
            Some(token.span.clone()),
        )]);
    }
    Ok(parsed)
}

fn tokenize(source: &str) -> Result<Vec<Token>, Vec<Diagnostic>> {
    let mut tokens = Vec::new();
    let mut chars = source.char_indices().peekable();

    while let Some((offset, ch)) = chars.next() {
        if ch.is_whitespace() {
            continue;
        }

        match ch {
            '/' if chars.peek().is_some_and(|(_, next)| *next == '/') => {
                chars.next();
                for (_, comment_ch) in chars.by_ref() {
                    if comment_ch == '\n' {
                        break;
                    }
                }
                continue;
            }
            '/' if chars.peek().is_some_and(|(_, next)| *next == '*') => {
                chars.next();
                let mut closed = false;
                let mut previous_star = false;
                for (_, comment_ch) in chars.by_ref() {
                    if previous_star && comment_ch == '/' {
                        closed = true;
                        break;
                    }
                    previous_star = comment_ch == '*';
                }
                if !closed {
                    return Err(vec![Diagnostic::error(
                        "unterminated block comment",
                        Some(Span::point(offset)),
                    )]);
                }
                continue;
            }
            _ => {}
        }

        let start = offset;
        let kind = match ch {
            '(' => TokenKind::LParen,
            ')' => TokenKind::RParen,
            '{' => TokenKind::LBrace,
            '}' => TokenKind::RBrace,
            ';' => TokenKind::Semicolon,
            ':' => TokenKind::Colon,
            '+' => TokenKind::Plus,
            '*' => TokenKind::Star,
            '/' => TokenKind::Slash,
            '-' => {
                if let Some((_, '>')) = chars.peek().copied() {
                    chars.next();
                    tokens.push(Token {
                        kind: TokenKind::Arrow,
                        span: Span {
                            start,
                            end: start + 2,
                        },
                        text: "->".to_owned(),
                    });
                    continue;
                }
                TokenKind::Minus
            }
            '0'..='9' => {
                let mut end = offset + ch.len_utf8();
                while let Some((next_offset, next_ch)) = chars.peek().copied() {
                    if !next_ch.is_ascii_digit() {
                        break;
                    }
                    chars.next();
                    end = next_offset + next_ch.len_utf8();
                }
                let text = &source[start..end];
                let value = text.parse::<i32>().map_err(|_| {
                    vec![Diagnostic::error(
                        "integer literal is outside the signed 32-bit range",
                        Some(Span { start, end }),
                    )]
                })?;
                tokens.push(Token {
                    kind: TokenKind::Number(value),
                    span: Span { start, end },
                    text: text.to_owned(),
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
                let text = &source[start..end];
                let kind = match text {
                    "pub" => TokenKind::Pub,
                    "fn" => TokenKind::Fn,
                    "return" => TokenKind::Return,
                    _ => TokenKind::Ident(text.to_owned()),
                };
                tokens.push(Token {
                    kind,
                    span: Span { start, end },
                    text: text.to_owned(),
                });
                continue;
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
                start,
                end: start + ch.len_utf8(),
            },
            text: ch.to_string(),
        });
    }

    Ok(tokens)
}

struct Parser {
    tokens: Vec<Token>,
    index: usize,
}

impl Parser {
    fn parse_function(&mut self) -> Result<ParsedFunction, Vec<Diagnostic>> {
        let is_pub = self.matches(&TokenKind::Pub);
        self.expect(TokenKind::Fn, "expected fn item")?;
        let function_name = self.expect_entry_ident()?;
        self.expect(TokenKind::LParen, "expected '(' after function name")?;
        self.expect(TokenKind::RParen, "expected ')' after function parameters")?;
        self.expect(TokenKind::Arrow, "expected '->' return type")?;
        self.expect_i32()?;
        self.expect(TokenKind::LBrace, "expected '{' before function body")?;

        let has_return = self.matches(&TokenKind::Return);
        let expr_tokens = self.collect_expr_tokens()?;
        if has_return {
            self.expect(TokenKind::Semicolon, "expected ';' after return expression")?;
        } else {
            self.matches(&TokenKind::Semicolon);
        }
        self.expect(TokenKind::RBrace, "expected '}' after function body")?;

        let rust_expr = format_rust_expr(&expr_tokens);
        let c_expr = translate_expr_to_c(&expr_tokens)?;

        Ok(ParsedFunction {
            is_pub,
            function_name,
            rust_expr,
            c_expr,
        })
    }

    fn collect_expr_tokens(&mut self) -> Result<Vec<Token>, Vec<Diagnostic>> {
        let mut depth = 0usize;
        let mut expr_tokens = Vec::new();

        while let Some(token) = self.peek() {
            match token.kind {
                TokenKind::Semicolon | TokenKind::RBrace if depth == 0 => break,
                TokenKind::LParen => {
                    depth += 1;
                    expr_tokens.push(self.advance().expect("peeked token"));
                }
                TokenKind::RParen => {
                    depth = depth.saturating_sub(1);
                    expr_tokens.push(self.advance().expect("peeked token"));
                }
                _ => expr_tokens.push(self.advance().expect("peeked token")),
            }
        }

        if expr_tokens.is_empty() {
            return Err(vec![Diagnostic::error(
                "expected i32 expression in run body",
                self.current_span(),
            )]);
        }

        Ok(expr_tokens)
    }

    fn expect_i32(&mut self) -> Result<(), Vec<Diagnostic>> {
        match self.advance() {
            Some(Token {
                kind: TokenKind::Ident(value),
                ..
            }) if value == "i32" => Ok(()),
            Some(token) => Err(vec![Diagnostic::error(
                "expected i32 return type",
                Some(token.span),
            )]),
            None => Err(vec![Diagnostic::error(
                "expected i32 return type",
                self.previous_span(),
            )]),
        }
    }

    fn expect_entry_ident(&mut self) -> Result<String, Vec<Diagnostic>> {
        match self.advance() {
            Some(Token {
                kind: TokenKind::Ident(value),
                span: _,
                ..
            }) if value == "main" || value == "run" => Ok(value),
            Some(token) => Err(vec![Diagnostic::error(
                "expected function name 'main' or 'run'",
                Some(token.span),
            )]),
            None => Err(vec![Diagnostic::error(
                "expected function name 'main' or 'run'",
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

fn format_rust_expr(tokens: &[Token]) -> String {
    let mut output = String::new();
    let mut previous_wants_space = false;

    for token in tokens {
        match token.kind {
            TokenKind::LParen => {
                output.push('(');
                previous_wants_space = false;
            }
            TokenKind::RParen => {
                output.push(')');
                previous_wants_space = true;
            }
            TokenKind::Plus | TokenKind::Minus | TokenKind::Star | TokenKind::Slash => {
                if !output.ends_with(' ') && !output.ends_with('(') {
                    output.push(' ');
                }
                output.push_str(match token.kind {
                    TokenKind::Plus => "+",
                    TokenKind::Minus => "-",
                    TokenKind::Star => "*",
                    TokenKind::Slash => "/",
                    _ => unreachable!(),
                });
                output.push(' ');
                previous_wants_space = false;
            }
            TokenKind::Number(_) => {
                if previous_wants_space {
                    output.push(' ');
                }
                output.push_str(&token.text);
                previous_wants_space = true;
            }
            _ => {
                if previous_wants_space {
                    output.push(' ');
                }
                output.push_str(&token.text);
                previous_wants_space = true;
            }
        }
    }

    output.trim().to_owned()
}

fn translate_expr_to_c(tokens: &[Token]) -> Result<String, Vec<Diagnostic>> {
    validate_expr_syntax(tokens, "Rust")?;
    let mut output = String::new();

    for token in tokens {
        match token.kind {
            TokenKind::Number(_) => output.push_str(&token.text),
            TokenKind::LParen => output.push('('),
            TokenKind::RParen => output.push(')'),
            TokenKind::Plus => output.push('+'),
            TokenKind::Minus => output.push('-'),
            TokenKind::Star => output.push('*'),
            TokenKind::Slash => output.push('/'),
            _ => {
                return Err(vec![Diagnostic::error(
                    "unsupported token in Rust v1 expression",
                    Some(token.span.clone()),
                )]);
            }
        }
    }

    Ok(output)
}

fn validate_expr_syntax(tokens: &[Token], language: &str) -> Result<(), Vec<Diagnostic>> {
    let mut expect_operand = true;
    let mut depth = 0usize;

    for token in tokens {
        match token.kind {
            TokenKind::Number(_) => {
                if !expect_operand {
                    return Err(vec![Diagnostic::error(
                        format!("expected operator before value in {language} v1 expression"),
                        Some(token.span.clone()),
                    )]);
                }
                expect_operand = false;
            }
            TokenKind::LParen => {
                if !expect_operand {
                    return Err(vec![Diagnostic::error(
                        format!("expected operator before '(' in {language} v1 expression"),
                        Some(token.span.clone()),
                    )]);
                }
                depth += 1;
            }
            TokenKind::RParen => {
                if expect_operand {
                    return Err(vec![Diagnostic::error(
                        format!("expected value before ')' in {language} v1 expression"),
                        Some(token.span.clone()),
                    )]);
                }
                if depth == 0 {
                    return Err(vec![Diagnostic::error(
                        format!("unmatched ')' in {language} v1 expression"),
                        Some(token.span.clone()),
                    )]);
                }
                depth -= 1;
                expect_operand = false;
            }
            TokenKind::Plus | TokenKind::Minus if expect_operand => {}
            TokenKind::Plus | TokenKind::Minus | TokenKind::Star | TokenKind::Slash => {
                if expect_operand {
                    return Err(vec![Diagnostic::error(
                        format!("expected value before operator in {language} v1 expression"),
                        Some(token.span.clone()),
                    )]);
                }
                expect_operand = true;
            }
            _ => {}
        }
    }

    if depth > 0 {
        return Err(vec![Diagnostic::error(
            format!("unclosed '(' in {language} v1 expression"),
            tokens.last().map(|token| token.span.clone()),
        )]);
    }

    if expect_operand {
        return Err(vec![Diagnostic::error(
            format!("expected value after operator in {language} v1 expression"),
            tokens.last().map(|token| token.span.clone()),
        )]);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use language_core::Severity;

    #[test]
    fn compiles_minimal_main_function_to_valid_wasm() {
        let output = compile("pub fn main() -> i32 { 42 }").expect("compile");
        wasmparser::Validator::new()
            .validate_all(&output.wasm)
            .expect("valid wasm");
        assert!(output.metadata.wasm_bytes > 0);
    }

    #[test]
    fn accepts_return_statement_and_comments() {
        compile("fn run() -> i32 { // result\n return 5 + /* gap */ 6 * 7; }").expect("compile");
    }

    #[test]
    fn rejects_wrong_function_name() {
        let diagnostics = lint("fn answer() -> i32 { 42 }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("main"));
    }

    #[test]
    fn rejects_malformed_expression() {
        let diagnostics = lint("fn main() -> i32 { 1 2 }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("operator"));
    }

    #[test]
    fn formats_supported_functions() {
        assert_eq!(
            format("pub fn run()->i32{return 5+6*7;}"),
            "pub fn run() -> i32 {\n    5 + 6 * 7\n}\n"
        );
    }

    #[test]
    fn language_info_examples_compile() {
        let info = language_info();
        assert_eq!(info.id, "rust");
        assert!(!info.docs.examples.is_empty());
        serde_json::to_string(&info).expect("language info serializes");

        for example in examples() {
            compile(&example.source).expect("example compiles");
        }
    }
}
