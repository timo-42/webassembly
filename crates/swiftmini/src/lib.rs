use language_core::{
    CompileOutput, Diagnostic, LanguageDocs, LanguageExample, LanguageFeature, LanguageInfo,
    LanguageLimitation, LanguageRuntimeContract, LimitationCategory, LimitationStatus,
    RuntimeExport, Span,
};

#[derive(Debug, Clone, PartialEq, Eq)]
enum TokenKind {
    Func,
    Return,
    Ident(String),
    Number(i64),
    LParen,
    RParen,
    LBrace,
    RBrace,
    Plus,
    Minus,
    Star,
    Slash,
    Semicolon,
    Arrow,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Token {
    kind: TokenKind,
    span: Span,
    text: String,
}

pub fn language_info() -> LanguageInfo {
    LanguageInfo {
        id: "swift".to_owned(),
        name: "Swift".to_owned(),
        extensions: vec!["swift".to_owned()],
        capabilities: vec!["compile".to_owned(), "format".to_owned(), "lint".to_owned()],
        docs: language_docs(),
    }
}

pub fn examples() -> Vec<LanguageExample> {
    vec![
        LanguageExample {
            id: "return-42".to_owned(),
            title: "Return 42".to_owned(),
            description: "A minimal Swift function returning a 32-bit integer."
                .to_owned(),
            source: "func main() -> Int32 {\n    return 42\n}\n".to_owned(),
            stdin: String::new(),
            expected_stdout: "42".to_owned(),
        },
        LanguageExample {
            id: "run-comments".to_owned(),
            title: "Run with comments".to_owned(),
            description: "Uses Swift comments and integer operator precedence in a run function."
                .to_owned(),
            source: "/* Swift v1 keeps the surface tiny. */\nfunc run() -> Int32 {\n    // unary plus and parentheses are accepted.\n    return +(5 + 6*7)\n}\n"
                .to_owned(),
            stdin: String::new(),
            expected_stdout: "47".to_owned(),
        },
    ]
}

fn language_docs() -> LanguageDocs {
    LanguageDocs {
        summary: "A first-pass Swift-to-WebAssembly compiler for one Int32-returning function."
            .to_owned(),
        description: "Compiles a deliberately small Swift subset directly into a WebAssembly binary. The first slice accepts a single func main() -> Int32 or func run() -> Int32 body with one return expression or tail expression."
            .to_owned(),
        features: vec![
            LanguageFeature {
                title: "Integer entry function".to_owned(),
                description: "Accepts one func main() -> Int32 or func run() -> Int32 definition.".to_owned(),
            },
            LanguageFeature {
                title: "Integer expressions".to_owned(),
                description: "Supports decimal i32 literals, parentheses, unary plus/minus, and + - * / operators.".to_owned(),
            },
            LanguageFeature {
                title: "Swift comments".to_owned(),
                description: "Supports // line comments and /* block comments */ before compiling.".to_owned(),
            },
        ],
        limitations: vec![
            LanguageLimitation {
                category: LimitationCategory::Syntax,
                status: LimitationStatus::Partial,
                title: "One function".to_owned(),
                description: "Only one main or run function returning Int32 is accepted.".to_owned(),
                full_language_behavior: "Swift supports modules, imports, declarations, statements, multiple source files, protocols, extensions, generics, async functions, closures, classes, structs, enums, and more.".to_owned(),
                workaround: "Keep examples to one return-value function until later Swift passes add locals and statements.".to_owned(),
            },
            LanguageLimitation {
                category: LimitationCategory::Types,
                status: LimitationStatus::Partial,
                title: "Only Int32 arithmetic".to_owned(),
                description: "All expression values are compiled as WebAssembly i32 operations.".to_owned(),
                full_language_behavior: "Swift has strict static typing, numeric protocols, multiple integer and floating-point widths, conversions, overflow operators, optionals, generics, and type inference.".to_owned(),
                workaround: "Use small integer examples that fit signed 32-bit arithmetic.".to_owned(),
            },
            LanguageLimitation {
                category: LimitationCategory::Tooling,
                status: LimitationStatus::Unsupported,
                title: "No imports, modules, or standard library".to_owned(),
                description: "The compiler does not implement imports, modules, SwiftPM packages, Foundation, or standard library calls yet.".to_owned(),
                full_language_behavior: "Practical Swift compilation normally includes module interfaces, SwiftPM or build-system metadata, the standard library, runtime support, ABI details, and target-specific code generation.".to_owned(),
                workaround: "Use pure return-value examples for now.".to_owned(),
            },
        ],
        examples: examples(),
        runtime: LanguageRuntimeContract {
            description: "Generated modules export a run function that evaluates the source main or run body and returns its i32 result.".to_owned(),
            exports: vec![RuntimeExport {
                name: "run".to_owned(),
                signature: "() -> i32".to_owned(),
                description: "Runs the compiled Swift subset function body and returns its i32 value.".to_owned(),
            }],
            input: "No stdin is read in the current Swift subset.".to_owned(),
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
        Ok(parsed) => format!(
            "func {}() -> Int32 {{\n    return {}\n}}\n",
            parsed.function_name, parsed.swift_expr
        ),
        Err(_) => source.trim().to_owned() + "\n",
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedFunction {
    function_name: String,
    swift_expr: String,
    c_expr: String,
}

fn parse(source: &str) -> Result<ParsedFunction, Vec<Diagnostic>> {
    let tokens = tokenize(source)?;
    let mut parser = Parser { tokens, index: 0 };
    let parsed = parser.parse_file()?;
    if let Some(token) = parser.peek() {
        return Err(vec![Diagnostic::error(
            "unexpected tokens after Swift function",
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
                let mut depth = 1usize;
                let mut closed = false;
                let mut previous_slash = false;
                let mut previous_star = false;
                for (_, comment_ch) in chars.by_ref() {
                    if previous_slash && comment_ch == '*' {
                        depth += 1;
                        previous_slash = false;
                        previous_star = false;
                        continue;
                    }
                    if previous_star && comment_ch == '/' {
                        depth -= 1;
                        if depth == 0 {
                            closed = true;
                            break;
                        }
                        previous_slash = false;
                        previous_star = false;
                        continue;
                    }
                    previous_slash = comment_ch == '/';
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
            '+' => TokenKind::Plus,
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
            '*' => TokenKind::Star,
            '/' => TokenKind::Slash,
            ';' => TokenKind::Semicolon,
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
                let value = text.parse::<i64>().map_err(|_| {
                    vec![Diagnostic::error(
                        "integer literal is outside the signed 32-bit range",
                        Some(Span { start, end }),
                    )]
                })?;
                if value > 2_147_483_648 {
                    return Err(vec![Diagnostic::error(
                        "integer literal is outside the signed 32-bit range",
                        Some(Span { start, end }),
                    )]);
                }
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
                    "func" => TokenKind::Func,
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
    fn parse_file(&mut self) -> Result<ParsedFunction, Vec<Diagnostic>> {
        self.expect(TokenKind::Func, "expected func declaration")?;
        let function_name = self.expect_entry_ident()?;
        self.expect(TokenKind::LParen, "expected '(' after function name")?;
        self.expect(TokenKind::RParen, "expected ')' after function parameters")?;
        self.expect(TokenKind::Arrow, "expected '->' return type")?;
        self.expect_int_type()?;
        self.expect(TokenKind::LBrace, "expected '{' before function body")?;
        self.matches(&TokenKind::Return);
        let expr_tokens = self.collect_expr_tokens()?;
        self.matches(&TokenKind::Semicolon);
        self.expect(TokenKind::RBrace, "expected '}' after function body")?;

        Ok(ParsedFunction {
            function_name,
            swift_expr: format_swift_expr(&expr_tokens),
            c_expr: translate_expr_to_c(&expr_tokens)?,
        })
    }

    fn collect_expr_tokens(&mut self) -> Result<Vec<Token>, Vec<Diagnostic>> {
        let mut depth = 0usize;
        let mut expr_tokens = Vec::new();

        while let Some(token) = self.peek() {
            match token.kind {
                TokenKind::RBrace | TokenKind::Semicolon if depth == 0 => break,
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
                "expected Int32 expression in function body",
                self.current_span(),
            )]);
        }

        Ok(expr_tokens)
    }

    fn expect_int_type(&mut self) -> Result<(), Vec<Diagnostic>> {
        match self.advance() {
            Some(Token {
                kind: TokenKind::Ident(value),
                ..
            }) if value == "Int32" => Ok(()),
            Some(token) => Err(vec![Diagnostic::error(
                "expected Int32 return type",
                Some(token.span),
            )]),
            None => Err(vec![Diagnostic::error(
                "expected Int32 return type",
                self.previous_span(),
            )]),
        }
    }

    fn expect_entry_ident(&mut self) -> Result<String, Vec<Diagnostic>> {
        match self.advance() {
            Some(Token {
                kind: TokenKind::Ident(value),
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

fn format_swift_expr(tokens: &[Token]) -> String {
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
    validate_expr_syntax(tokens, "Swift")?;
    let mut output = String::new();
    let mut index = 0;

    while let Some(token) = tokens.get(index) {
        match token.kind {
            TokenKind::Number(value) => {
                if value > i32::MAX as i64 {
                    return Err(vec![Diagnostic::error(
                        "integer literal is outside the signed 32-bit range",
                        Some(token.span.clone()),
                    )]);
                }
                output.push_str(&token.text);
            }
            TokenKind::LParen => output.push('('),
            TokenKind::RParen => output.push(')'),
            TokenKind::Plus => output.push('+'),
            TokenKind::Minus if is_unary_operator(tokens, index) => {
                if let Some(end) = consume_int32_min_operand(tokens, index + 1) {
                    output.push_str("(-2147483647-1)");
                    index = end;
                    continue;
                }
                output.push('-');
            }
            TokenKind::Minus => output.push('-'),
            TokenKind::Star => output.push('*'),
            TokenKind::Slash => output.push('/'),
            _ => {
                return Err(vec![Diagnostic::error(
                    "unsupported token in Swift v1 expression",
                    Some(token.span.clone()),
                )]);
            }
        }
        index += 1;
    }

    Ok(output)
}

fn consume_int32_min_operand(tokens: &[Token], index: usize) -> Option<usize> {
    match tokens.get(index).map(|token| &token.kind) {
        Some(TokenKind::Number(2_147_483_648)) => Some(index + 1),
        Some(TokenKind::LParen) => {
            let end = consume_int32_min_operand(tokens, index + 1)?;
            if matches!(
                tokens.get(end).map(|token| &token.kind),
                Some(TokenKind::RParen)
            ) {
                Some(end + 1)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn is_unary_operator(tokens: &[Token], index: usize) -> bool {
    index == 0
        || matches!(
            tokens.get(index - 1).map(|token| &token.kind),
            Some(
                TokenKind::LParen
                    | TokenKind::Plus
                    | TokenKind::Minus
                    | TokenKind::Star
                    | TokenKind::Slash
            )
        )
}

fn validate_expr_syntax(tokens: &[Token], language: &str) -> Result<(), Vec<Diagnostic>> {
    let mut expect_operand = true;
    let mut depth = 0usize;

    for token in tokens {
        match token.kind {
            TokenKind::Number(value) => {
                if !expect_operand {
                    return Err(vec![Diagnostic::error(
                        format!("expected operator before value in {language} v1 expression"),
                        Some(token.span.clone()),
                    )]);
                }
                if value > 2_147_483_648 {
                    return Err(vec![Diagnostic::error(
                        format!("integer literal is outside the signed 32-bit range in {language} v1 expression"),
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
    fn compiles_minimal_main_to_valid_wasm() {
        let output = compile("func main() -> Int32 {\n    return 42\n}\n").expect("compile");
        wasmparser::Validator::new()
            .validate_all(&output.wasm)
            .expect("valid wasm");
        assert_eq!(output.diagnostics, Vec::new());
        assert!(output.metadata.wasm_bytes > 0);
    }

    #[test]
    fn accepts_run_with_comments_and_precedence() {
        let output = compile(
            "/* keep it tiny */\nfunc run() -> Int32 {\n    // arithmetic works\n    return -(5 + 6) * 7 / 11\n}\n",
        )
        .expect("compile");
        assert!(output.metadata.instructions >= 5);
    }

    #[test]
    fn accepts_tail_expression() {
        compile("func run() -> Int32 { 5 + 6 * 7 }").expect("compile");
    }

    #[test]
    fn accepts_int32_min_literal() {
        compile("func run() -> Int32 { return -2147483648 }").expect("compile");
    }

    #[test]
    fn accepts_parenthesized_int32_min_literal() {
        compile("func run() -> Int32 { return -(2147483648) }").expect("compile");
    }

    #[test]
    fn accepts_deeply_parenthesized_int32_min_literal() {
        compile("func run() -> Int32 { return -((2147483648)) }").expect("compile");
    }

    #[test]
    fn accepts_nested_block_comments() {
        compile("/* outer /* inner */ still outer */ func run() -> Int32 { return 42 }")
            .expect("compile");
    }

    #[test]
    fn rejects_positive_literal_outside_i32_range() {
        let diagnostics = lint("func run() -> Int32 { return 2147483648 }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("signed 32-bit"));
    }

    #[test]
    fn rejects_wrong_function_name() {
        let diagnostics = lint("func answer() -> Int32 { return 1 }\n");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("main"));
    }

    #[test]
    fn rejects_malformed_expression() {
        let diagnostics = lint("func main() -> Int32 { return 1 2 }\n");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("operator"));
    }

    #[test]
    fn formats_supported_programs() {
        assert_eq!(
            format("func run()->Int32{return 5+6*7}\n"),
            "func run() -> Int32 {\n    return 5 + 6 * 7\n}\n"
        );
    }

    #[test]
    fn language_info_examples_compile() {
        let info = language_info();
        assert_eq!(info.id, "swift");
        assert!(!info.docs.examples.is_empty());
        serde_json::to_string(&info).expect("language info serializes");

        for example in examples() {
            compile(&example.source).expect("example compiles");
        }
    }
}
