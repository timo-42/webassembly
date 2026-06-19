use language_core::{
    CompileOutput, Diagnostic, LanguageDocs, LanguageExample, LanguageFeature, LanguageInfo,
    LanguageLimitation, LanguageRuntimeContract, LimitationCategory, LimitationStatus,
    RuntimeExport, Span,
};

#[derive(Debug, Clone, PartialEq, Eq)]
enum TokenKind {
    Int,
    Return,
    Autoreleasepool,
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
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Token {
    kind: TokenKind,
    span: Span,
    text: String,
}

pub fn language_info() -> LanguageInfo {
    LanguageInfo {
        id: "objectivec".to_owned(),
        name: "Objective-C".to_owned(),
        extensions: vec!["m".to_owned(), "mm".to_owned()],
        capabilities: vec!["compile".to_owned(), "format".to_owned(), "lint".to_owned()],
        docs: language_docs(),
    }
}

pub fn examples() -> Vec<LanguageExample> {
    vec![
        LanguageExample {
            id: "return-42".to_owned(),
            title: "Return 42".to_owned(),
            description: "A minimal Foundation-free Objective-C entry point returning an integer."
                .to_owned(),
            source: "int main(void) {\n    return 42;\n}\n".to_owned(),
            stdin: String::new(),
            expected_stdout: "42".to_owned(),
        },
        LanguageExample {
            id: "autoreleasepool-arithmetic".to_owned(),
            title: "Autorelease Pool Arithmetic".to_owned(),
            description: "Uses an Objective-C @autoreleasepool block and integer operator precedence."
                .to_owned(),
            source: "int run(void) {\n    @autoreleasepool {\n        // Objective-C comments are supported.\n        return 5 + 6 * 7;\n    }\n}\n"
                .to_owned(),
            stdin: String::new(),
            expected_stdout: "47".to_owned(),
        },
    ]
}

fn language_docs() -> LanguageDocs {
    LanguageDocs {
        summary: "A first-pass Objective-C-to-WebAssembly compiler for one integer entry point."
            .to_owned(),
        description: "Parses a deliberately small Foundation-free Objective-C subset and lowers it through the shared C-subset backend to produce a WebAssembly binary. The first slice accepts one int main(void) or int run(void) body with a single return expression, optionally wrapped in @autoreleasepool."
            .to_owned(),
        features: vec![
            LanguageFeature {
                title: "Integer entry function".to_owned(),
                description: "Accepts one int main() or int run() function, with optional void parameter spelling.".to_owned(),
            },
            LanguageFeature {
                title: "Objective-C autorelease block".to_owned(),
                description: "Allows the return statement to be wrapped in one @autoreleasepool block.".to_owned(),
            },
            LanguageFeature {
                title: "Integer expressions".to_owned(),
                description: "Supports decimal i32 literals, parentheses, unary plus/minus, and + - * / operators.".to_owned(),
            },
            LanguageFeature {
                title: "C-family comments".to_owned(),
                description: "Supports // line comments and /* block comments */ before compiling.".to_owned(),
            },
        ],
        limitations: vec![
            LanguageLimitation {
                category: LimitationCategory::Syntax,
                status: LimitationStatus::Partial,
                title: "One return statement".to_owned(),
                description: "Only one main or run function with one return expression is accepted.".to_owned(),
                full_language_behavior: "Objective-C supports C declarations and statements plus interfaces, implementations, message sends, properties, categories, protocols, blocks, exceptions, and multiple translation units.".to_owned(),
                workaround: "Keep examples to one return-value function until later Objective-C passes add declarations and message syntax.".to_owned(),
            },
            LanguageLimitation {
                category: LimitationCategory::Types,
                status: LimitationStatus::Partial,
                title: "Only signed 32-bit int arithmetic".to_owned(),
                description: "All expression values are compiled as WebAssembly i32 operations.".to_owned(),
                full_language_behavior: "Objective-C inherits C integer semantics and adds object pointer types, dynamic dispatch, protocols, and runtime metadata.".to_owned(),
                workaround: "Use small integer examples that fit signed 32-bit arithmetic.".to_owned(),
            },
            LanguageLimitation {
                category: LimitationCategory::Tooling,
                status: LimitationStatus::Unsupported,
                title: "No Objective-C runtime, headers, or Foundation".to_owned(),
                description: "The compiler does not implement imports, @interface, @implementation, message sends, NSObject, Foundation, or runtime services yet.".to_owned(),
                full_language_behavior: "Practical Objective-C compilation normally includes preprocessing, headers, clang-compatible parsing, object files, a runtime, selectors, classes, and linked frameworks or libraries.".to_owned(),
                workaround: "Use Foundation-free return-value examples for now.".to_owned(),
            },
        ],
        examples: examples(),
        runtime: LanguageRuntimeContract {
            description: "Generated modules export a run function that evaluates the source main or run body and returns its i32 result.".to_owned(),
            exports: vec![RuntimeExport {
                name: "run".to_owned(),
                signature: "() -> i32".to_owned(),
                description: "Runs the compiled Objective-C subset function body and returns its i32 value.".to_owned(),
            }],
            input: "No stdin is read in the current Objective-C subset.".to_owned(),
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
        Ok(parsed) if parsed.uses_autoreleasepool => format!(
            "int {}(void) {{\n    @autoreleasepool {{\n        return {};\n    }}\n}}\n",
            parsed.function_name, parsed.objc_expr
        ),
        Ok(parsed) => format!(
            "int {}(void) {{\n    return {};\n}}\n",
            parsed.function_name, parsed.objc_expr
        ),
        Err(_) => source.trim().to_owned() + "\n",
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedFunction {
    function_name: String,
    objc_expr: String,
    c_expr: String,
    uses_autoreleasepool: bool,
}

fn parse(source: &str) -> Result<ParsedFunction, Vec<Diagnostic>> {
    let tokens = tokenize(source)?;
    let mut parser = Parser { tokens, index: 0 };
    let parsed = parser.parse_file()?;
    if let Some(token) = parser.peek() {
        return Err(vec![Diagnostic::error(
            "unexpected tokens after Objective-C function",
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
                let mut previous_star = false;
                let mut closed = false;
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
        let (kind, end) = match ch {
            '(' => (TokenKind::LParen, offset + ch.len_utf8()),
            ')' => (TokenKind::RParen, offset + ch.len_utf8()),
            '{' => (TokenKind::LBrace, offset + ch.len_utf8()),
            '}' => (TokenKind::RBrace, offset + ch.len_utf8()),
            ';' => (TokenKind::Semicolon, offset + ch.len_utf8()),
            '+' => (TokenKind::Plus, offset + ch.len_utf8()),
            '-' => (TokenKind::Minus, offset + ch.len_utf8()),
            '*' => (TokenKind::Star, offset + ch.len_utf8()),
            '/' => (TokenKind::Slash, offset + ch.len_utf8()),
            '@' => {
                let Some((_, first)) = chars.peek().copied() else {
                    return Err(vec![Diagnostic::error(
                        "expected Objective-C directive after @",
                        Some(Span::point(offset)),
                    )]);
                };
                if !(first.is_ascii_alphabetic() || first == '_') {
                    return Err(vec![Diagnostic::error(
                        "expected Objective-C directive after @",
                        Some(Span::point(offset)),
                    )]);
                }
                let mut end = offset + ch.len_utf8();
                while let Some((next_offset, next_ch)) = chars.peek().copied() {
                    if !(next_ch.is_ascii_alphanumeric() || next_ch == '_') {
                        break;
                    }
                    chars.next();
                    end = next_offset + next_ch.len_utf8();
                }
                match &source[offset..end] {
                    "@autoreleasepool" => (TokenKind::Autoreleasepool, end),
                    directive => {
                        return Err(vec![Diagnostic::error(
                            format!("unsupported Objective-C directive '{directive}'"),
                            Some(Span { start: offset, end }),
                        )]);
                    }
                }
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
                let kind = match &source[start..end] {
                    "int" => TokenKind::Int,
                    "return" => TokenKind::Return,
                    value => TokenKind::Ident(value.to_owned()),
                };
                (kind, end)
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
            span: Span { start, end },
            text: source[start..end].to_owned(),
        });
    }

    Ok(tokens)
}

#[derive(Debug, Clone)]
struct Parser {
    tokens: Vec<Token>,
    index: usize,
}

impl Parser {
    fn parse_file(&mut self) -> Result<ParsedFunction, Vec<Diagnostic>> {
        self.expect_simple(&TokenKind::Int, "expected int return type")?;
        let name = self.expect_identifier("expected Objective-C entry function name")?;
        if name != "main" && name != "run" {
            return Err(vec![Diagnostic::error(
                "expected main or run Objective-C entry function",
                self.previous_span(),
            )]);
        }
        self.expect_simple(&TokenKind::LParen, "expected ( after function name")?;
        if self.peek_identifier("void") {
            self.advance();
        }
        self.expect_simple(&TokenKind::RParen, "expected ) after parameter list")?;
        self.expect_simple(&TokenKind::LBrace, "expected function body")?;

        let uses_autoreleasepool = self.consume_simple(&TokenKind::Autoreleasepool);
        if uses_autoreleasepool {
            self.expect_simple(&TokenKind::LBrace, "expected { after @autoreleasepool")?;
        }

        self.expect_simple(&TokenKind::Return, "expected return statement")?;
        let expr = self.parse_expression()?;
        self.expect_simple(&TokenKind::Semicolon, "expected ; after return expression")?;

        if uses_autoreleasepool {
            self.expect_simple(&TokenKind::RBrace, "expected } after @autoreleasepool body")?;
        }
        self.expect_simple(&TokenKind::RBrace, "expected } after function body")?;

        Ok(ParsedFunction {
            function_name: name,
            objc_expr: expr.objc,
            c_expr: expr.c,
            uses_autoreleasepool,
        })
    }

    fn parse_expression(&mut self) -> Result<ParsedExpr, Vec<Diagnostic>> {
        self.parse_additive()
    }

    fn parse_additive(&mut self) -> Result<ParsedExpr, Vec<Diagnostic>> {
        let mut expr = self.parse_multiplicative()?;
        loop {
            let op = if self.consume_simple(&TokenKind::Plus) {
                "+"
            } else if self.consume_simple(&TokenKind::Minus) {
                "-"
            } else {
                break;
            };
            let rhs = self.parse_multiplicative()?;
            expr = ParsedExpr {
                objc: format!("{} {} {}", expr.objc, op, rhs.objc),
                c: format!("{} {} {}", expr.c, op, rhs.c),
            };
        }
        Ok(expr)
    }

    fn parse_multiplicative(&mut self) -> Result<ParsedExpr, Vec<Diagnostic>> {
        let mut expr = self.parse_unary()?;
        loop {
            let op = if self.consume_simple(&TokenKind::Star) {
                "*"
            } else if self.consume_simple(&TokenKind::Slash) {
                "/"
            } else {
                break;
            };
            let rhs = self.parse_unary()?;
            expr = ParsedExpr {
                objc: format!("{} {} {}", expr.objc, op, rhs.objc),
                c: format!("{} {} {}", expr.c, op, rhs.c),
            };
        }
        Ok(expr)
    }

    fn parse_unary(&mut self) -> Result<ParsedExpr, Vec<Diagnostic>> {
        if self.consume_simple(&TokenKind::Plus) {
            let expr = self.parse_unary()?;
            Ok(ParsedExpr {
                objc: format!("+{}", expr.objc),
                c: format!("+{}", expr.c),
            })
        } else if self.consume_simple(&TokenKind::Minus) {
            if let Some(operand) = self.consume_int32_min_operand() {
                return Ok(ParsedExpr {
                    objc: format!("-{}", operand),
                    c: "(-2147483647 - 1)".to_owned(),
                });
            }
            let expr = self.parse_unary()?;
            Ok(ParsedExpr {
                objc: format!("-{}", expr.objc),
                c: format!("-{}", expr.c),
            })
        } else {
            self.parse_primary()
        }
    }

    fn consume_int32_min_operand(&mut self) -> Option<String> {
        match self.peek().map(|token| &token.kind) {
            Some(TokenKind::Number(2_147_483_648)) => {
                let token = self.advance().expect("peeked token");
                Some(token.text)
            }
            Some(TokenKind::LParen) => {
                let checkpoint = self.index;
                self.advance();
                if let Some(operand) = self.consume_int32_min_operand() {
                    if self.consume_simple(&TokenKind::RParen) {
                        Some(format!("({operand})"))
                    } else {
                        self.index = checkpoint;
                        None
                    }
                } else {
                    self.index = checkpoint;
                    None
                }
            }
            _ => None,
        }
    }

    fn parse_primary(&mut self) -> Result<ParsedExpr, Vec<Diagnostic>> {
        if self.consume_simple(&TokenKind::LParen) {
            let expr = self.parse_expression()?;
            self.expect_simple(&TokenKind::RParen, "expected ) after expression")?;
            return Ok(ParsedExpr {
                objc: format!("({})", expr.objc),
                c: format!("({})", expr.c),
            });
        }

        let Some(token) = self.advance() else {
            return Err(vec![Diagnostic::error("expected expression", None)]);
        };
        match token.kind {
            TokenKind::Number(value) => {
                if value > i32::MAX as i64 {
                    return Err(vec![Diagnostic::error(
                        "integer literal is outside the signed 32-bit range",
                        Some(token.span),
                    )]);
                }
                Ok(ParsedExpr {
                    objc: token.text.clone(),
                    c: token.text,
                })
            }
            _ => Err(vec![Diagnostic::error(
                "expected integer literal or parenthesized expression",
                Some(token.span),
            )]),
        }
    }

    fn expect_identifier(&mut self, message: &str) -> Result<String, Vec<Diagnostic>> {
        let Some(token) = self.advance() else {
            return Err(vec![Diagnostic::error(message, None)]);
        };
        match token.kind {
            TokenKind::Ident(value) => Ok(value),
            _ => Err(vec![Diagnostic::error(message, Some(token.span))]),
        }
    }

    fn expect_simple(
        &mut self,
        expected: &TokenKind,
        message: &str,
    ) -> Result<(), Vec<Diagnostic>> {
        if self.consume_simple(expected) {
            Ok(())
        } else {
            Err(vec![Diagnostic::error(
                message,
                self.peek().map(|token| token.span.clone()),
            )])
        }
    }

    fn consume_simple(&mut self, expected: &TokenKind) -> bool {
        if self
            .peek()
            .is_some_and(|token| simple_kind_eq(&token.kind, expected))
        {
            self.index += 1;
            true
        } else {
            false
        }
    }

    fn peek_identifier(&self, expected: &str) -> bool {
        self.peek().is_some_and(|token| match &token.kind {
            TokenKind::Ident(value) => value == expected,
            _ => false,
        })
    }

    fn advance(&mut self) -> Option<Token> {
        let token = self.tokens.get(self.index).cloned();
        if token.is_some() {
            self.index += 1;
        }
        token
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.index)
    }

    fn previous_span(&self) -> Option<Span> {
        self.tokens
            .get(self.index.saturating_sub(1))
            .map(|token| token.span.clone())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedExpr {
    objc: String,
    c: String,
}

fn simple_kind_eq(left: &TokenKind, right: &TokenKind) -> bool {
    matches!(
        (left, right),
        (TokenKind::Int, TokenKind::Int)
            | (TokenKind::Return, TokenKind::Return)
            | (TokenKind::Autoreleasepool, TokenKind::Autoreleasepool)
            | (TokenKind::LParen, TokenKind::LParen)
            | (TokenKind::RParen, TokenKind::RParen)
            | (TokenKind::LBrace, TokenKind::LBrace)
            | (TokenKind::RBrace, TokenKind::RBrace)
            | (TokenKind::Plus, TokenKind::Plus)
            | (TokenKind::Minus, TokenKind::Minus)
            | (TokenKind::Star, TokenKind::Star)
            | (TokenKind::Slash, TokenKind::Slash)
            | (TokenKind::Semicolon, TokenKind::Semicolon)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiles_main_return_value() {
        let output = compile("int main(void) { return 42; }\n").expect("compile");
        assert!(!output.wasm.is_empty());
    }

    #[test]
    fn compiles_autoreleasepool_return_value() {
        let output = compile("int run() {\n  @autoreleasepool {\n    return 5 + 6 * 7;\n  }\n}\n")
            .expect("compile");
        assert!(!output.wasm.is_empty());
    }

    #[test]
    fn accepts_int32_min_literal() {
        compile("int run(void) { return -2147483648; }\n").expect("compile");
    }

    #[test]
    fn accepts_parenthesized_int32_min_literal() {
        compile("int run(void) { return -(2147483648); }\n").expect("compile");
    }

    #[test]
    fn accepts_deeply_parenthesized_int32_min_literal() {
        compile("int run(void) { return -((2147483648)); }\n").expect("compile");
    }

    #[test]
    fn rejects_positive_literal_outside_i32_range() {
        let diagnostics = lint("int run(void) { return 2147483648; }\n");
        assert_eq!(diagnostics.len(), 1);
        assert!(diagnostics[0].message.contains("signed 32-bit"));
    }

    #[test]
    fn formats_autoreleasepool_program() {
        assert_eq!(
            format("int run(){@autoreleasepool{return +(5+6*7);}}"),
            "int run(void) {\n    @autoreleasepool {\n        return +(5 + 6 * 7);\n    }\n}\n"
        );
    }

    #[test]
    fn rejects_message_send_for_now() {
        let diagnostics = compile("int main(void) { return [object value]; }\n")
            .expect_err("message send should be unsupported");
        assert!(diagnostics
            .iter()
            .any(|diagnostic| diagnostic.message.contains("unexpected character")));
    }

    #[test]
    fn rejects_non_entry_function() {
        let diagnostics =
            compile("int helper(void) { return 1; }\n").expect_err("helper should fail");
        assert!(diagnostics
            .iter()
            .any(|diagnostic| diagnostic.message.contains("main or run")));
    }
}
