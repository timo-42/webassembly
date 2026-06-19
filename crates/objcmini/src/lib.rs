use std::collections::BTreeMap;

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
    Equals,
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
            description: "Uses an Objective-C @autoreleasepool block, local int values, assignment, and integer operator precedence."
                .to_owned(),
            source: "int run(void) {\n    @autoreleasepool {\n        // Objective-C v2 supports straight-line int locals.\n        int value = 5 + 6 * 7;\n        value = value - 5;\n        return value;\n    }\n}\n"
                .to_owned(),
            stdin: String::new(),
            expected_stdout: "42".to_owned(),
        },
    ]
}

fn language_docs() -> LanguageDocs {
    LanguageDocs {
        summary: "A compact Objective-C-to-WebAssembly compiler for one integer entry point."
            .to_owned(),
        description: "Parses a deliberately small Foundation-free Objective-C subset and lowers it through the shared C-subset backend to produce a WebAssembly binary. The current slice accepts one int main(void) or int run(void) body with straight-line int locals, assignment, identifier expressions, and one final return expression, optionally wrapped in @autoreleasepool."
            .to_owned(),
        features: vec![
            LanguageFeature {
                title: "Integer entry function".to_owned(),
                description: "Accepts one int main() or int run() function, with optional void parameter spelling.".to_owned(),
            },
            LanguageFeature {
                title: "Objective-C autorelease block".to_owned(),
                description: "Allows the statement list to be wrapped in one @autoreleasepool block.".to_owned(),
            },
            LanguageFeature {
                title: "Straight-line locals".to_owned(),
                description: "Supports initialized int locals, assignment statements, and local identifier expressions before the final return.".to_owned(),
            },
            LanguageFeature {
                title: "Integer expressions".to_owned(),
                description: "Supports decimal i32 literals, local identifiers, parentheses, unary plus/minus, and + - * / operators.".to_owned(),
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
                title: "One function with straight-line statements".to_owned(),
                description: "Only one main or run function with initialized int locals, assignment statements, and one final return expression is accepted.".to_owned(),
                full_language_behavior: "Objective-C supports C declarations and statements plus interfaces, implementations, message sends, properties, categories, protocols, blocks, exceptions, and multiple translation units.".to_owned(),
                workaround: "Keep examples to one return-value function with simple scalar int locals until later Objective-C passes add message syntax and broader C statements.".to_owned(),
            },
            LanguageLimitation {
                category: LimitationCategory::Types,
                status: LimitationStatus::Partial,
                title: "Only signed 32-bit int arithmetic".to_owned(),
                description: "All local and expression values are compiled as WebAssembly i32 operations.".to_owned(),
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
    let mut c_source = "int main(void) {".to_owned();
    for statement in &parsed.body {
        match statement {
            BodyStmt::Decl(declaration) => {
                c_source.push_str(" int ");
                c_source.push_str(&declaration.c_name);
                c_source.push_str(" = ");
                c_source.push_str(&declaration.c_expr);
                c_source.push(';');
            }
            BodyStmt::Assign(assignment) => {
                c_source.push(' ');
                c_source.push_str(&assignment.c_name);
                c_source.push_str(" = ");
                c_source.push_str(&assignment.c_expr);
                c_source.push(';');
            }
        }
    }
    c_source.push_str(" return ");
    c_source.push_str(&parsed.result.c_expr);
    c_source.push_str("; }");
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
            let mut output = format!("int {}(void) {{\n", parsed.function_name);
            let indent = if parsed.uses_autoreleasepool {
                output.push_str("    @autoreleasepool {\n");
                "        "
            } else {
                "    "
            };
            for statement in &parsed.body {
                match statement {
                    BodyStmt::Decl(declaration) => {
                        output.push_str(indent);
                        output.push_str("int ");
                        output.push_str(&declaration.objc_name);
                        output.push_str(" = ");
                        output.push_str(&declaration.objc_expr);
                        output.push_str(";\n");
                    }
                    BodyStmt::Assign(assignment) => {
                        output.push_str(indent);
                        output.push_str(&assignment.objc_name);
                        output.push_str(" = ");
                        output.push_str(&assignment.objc_expr);
                        output.push_str(";\n");
                    }
                }
            }
            output.push_str(indent);
            output.push_str("return ");
            output.push_str(&parsed.result.objc_expr);
            output.push_str(";\n");
            if parsed.uses_autoreleasepool {
                output.push_str("    }\n");
            }
            output.push_str("}\n");
            output
        }
        Err(_) => source.trim().to_owned() + "\n",
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedFunction {
    function_name: String,
    body: Vec<BodyStmt>,
    result: ReturnStmt,
    uses_autoreleasepool: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum BodyStmt {
    Decl(DeclStmt),
    Assign(AssignStmt),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct DeclStmt {
    objc_name: String,
    c_name: String,
    objc_expr: String,
    c_expr: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct AssignStmt {
    objc_name: String,
    c_name: String,
    objc_expr: String,
    c_expr: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ReturnStmt {
    objc_expr: String,
    c_expr: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct LocalInfo {
    c_name: String,
}

fn parse(source: &str) -> Result<ParsedFunction, Vec<Diagnostic>> {
    let tokens = tokenize(source)?;
    let mut parser = Parser {
        tokens,
        index: 0,
        locals: BTreeMap::new(),
    };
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
            '=' => (TokenKind::Equals, offset + ch.len_utf8()),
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
    locals: BTreeMap<String, LocalInfo>,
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

        let mut body = Vec::new();
        while !self.peek_kind_is(&TokenKind::Return) {
            if self.peek_kind_is(&TokenKind::RBrace) {
                return Err(vec![Diagnostic::error(
                    "expected return statement",
                    self.peek().map(|token| token.span.clone()),
                )]);
            }
            if self.peek_kind_is(&TokenKind::Int) {
                body.push(BodyStmt::Decl(self.parse_declaration()?));
            } else if self.peek_assignment_start() {
                body.push(BodyStmt::Assign(self.parse_assignment()?));
            } else {
                break;
            }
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
            body,
            result: ReturnStmt {
                objc_expr: expr.objc,
                c_expr: expr.c,
            },
            uses_autoreleasepool,
        })
    }

    fn parse_declaration(&mut self) -> Result<DeclStmt, Vec<Diagnostic>> {
        self.expect_simple(&TokenKind::Int, "expected int declaration")?;
        let (objc_name, name_span) = self.expect_local_identifier("expected local name")?;
        if self.locals.contains_key(&objc_name) {
            return Err(vec![Diagnostic::error(
                format!("duplicate Objective-C local '{objc_name}'"),
                Some(name_span),
            )]);
        }
        self.expect_simple(&TokenKind::Equals, "expected = in local declaration")?;
        let expr = self.parse_expression()?;
        self.expect_simple(&TokenKind::Semicolon, "expected ; after local declaration")?;

        let c_name = format!("o{}", self.locals.len());
        let declaration = DeclStmt {
            objc_name: objc_name.clone(),
            c_name: c_name.clone(),
            objc_expr: expr.objc,
            c_expr: expr.c,
        };
        self.locals.insert(objc_name, LocalInfo { c_name });
        Ok(declaration)
    }

    fn parse_assignment(&mut self) -> Result<AssignStmt, Vec<Diagnostic>> {
        let (objc_name, name_span) = self.expect_local_identifier("expected assignment target")?;
        let Some(local) = self.locals.get(&objc_name).cloned() else {
            return Err(vec![Diagnostic::error(
                format!("assignment to undeclared Objective-C local '{objc_name}'"),
                Some(name_span),
            )]);
        };
        self.expect_simple(&TokenKind::Equals, "expected = in assignment")?;
        let expr = self.parse_expression()?;
        self.expect_simple(&TokenKind::Semicolon, "expected ; after assignment")?;

        Ok(AssignStmt {
            objc_name,
            c_name: local.c_name,
            objc_expr: expr.objc,
            c_expr: expr.c,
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
            TokenKind::Ident(value) => {
                let Some(local) = self.locals.get(&value) else {
                    return Err(vec![Diagnostic::error(
                        format!("use of undeclared Objective-C local '{value}'"),
                        Some(token.span),
                    )]);
                };
                Ok(ParsedExpr {
                    objc: value,
                    c: local.c_name.clone(),
                })
            }
            _ => Err(vec![Diagnostic::error(
                "expected integer literal, local identifier, or parenthesized expression",
                Some(token.span),
            )]),
        }
    }

    fn expect_local_identifier(
        &mut self,
        message: &str,
    ) -> Result<(String, Span), Vec<Diagnostic>> {
        let Some(token) = self.advance() else {
            return Err(vec![Diagnostic::error(message, None)]);
        };
        match token.kind {
            TokenKind::Ident(value) if is_supported_local_name(&value) => Ok((value, token.span)),
            TokenKind::Ident(value) => Err(vec![Diagnostic::error(
                format!("unsupported Objective-C local name '{value}'"),
                Some(token.span),
            )]),
            _ => Err(vec![Diagnostic::error(message, Some(token.span))]),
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

    fn peek_assignment_start(&self) -> bool {
        matches!(
            self.peek().map(|token| &token.kind),
            Some(TokenKind::Ident(_))
        ) && matches!(
            self.tokens.get(self.index + 1).map(|token| &token.kind),
            Some(TokenKind::Equals)
        )
    }

    fn peek_kind_is(&self, expected: &TokenKind) -> bool {
        self.peek()
            .is_some_and(|token| simple_kind_eq(&token.kind, expected))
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

fn is_supported_local_name(value: &str) -> bool {
    matches!(value.chars().next(), Some(ch) if ch.is_ascii_alphabetic() || ch == '_')
        && value
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        && !matches!(
            value,
            "auto"
                | "break"
                | "case"
                | "char"
                | "const"
                | "continue"
                | "default"
                | "do"
                | "double"
                | "else"
                | "enum"
                | "extern"
                | "float"
                | "for"
                | "goto"
                | "if"
                | "inline"
                | "long"
                | "register"
                | "restrict"
                | "short"
                | "signed"
                | "sizeof"
                | "static"
                | "struct"
                | "switch"
                | "typedef"
                | "union"
                | "unsigned"
                | "void"
                | "volatile"
                | "while"
                | "return"
                | "int"
        )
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
            | (TokenKind::Equals, TokenKind::Equals)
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
    fn compiles_locals_assignments_and_identifier_expressions() {
        let output = compile("int main(void) { int x = 40; int y = 2; x = x + y; return x; }\n")
            .expect("compile");
        assert!(!output.wasm.is_empty());
    }

    #[test]
    fn compiles_autoreleasepool_with_locals() {
        compile(
            "int run(void) { @autoreleasepool { int value = 5 + 6 * 7; value = value - 5; return value; } }\n",
        )
        .expect("compile");
    }

    #[test]
    fn accepts_interleaved_declarations_and_assignments() {
        compile("int main(void) { int x = 1; x = 2; int y = x; return y; }\n").expect("compile");
    }

    #[test]
    fn accepts_interleaving_inside_autoreleasepool() {
        compile(
            "int run(void) { @autoreleasepool { int x = 1; x = x + 1; int y = x; return y; } }\n",
        )
        .expect("compile");
    }

    #[test]
    fn accepts_comments_around_local_statements() {
        compile(
            "int run(void) { /* before */ @autoreleasepool { // pool\n int x = 1; /* assign */ x = x + 1; // return\n return x; } }\n",
        )
        .expect("compile");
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
    fn rejects_use_before_declaration() {
        let diagnostics = lint("int run(void) { int x = y + 1; return x; }\n");
        assert_eq!(diagnostics.len(), 1);
        assert!(diagnostics[0]
            .message
            .contains("undeclared Objective-C local"));
    }

    #[test]
    fn rejects_duplicate_local_declaration() {
        let diagnostics = lint("int run(void) { int x = 1; int x = 2; return x; }\n");
        assert_eq!(diagnostics.len(), 1);
        assert!(diagnostics[0]
            .message
            .contains("duplicate Objective-C local"));
    }

    #[test]
    fn rejects_assignment_to_undeclared_local() {
        let diagnostics = lint("int run(void) { x = 1; return x; }\n");
        assert_eq!(diagnostics.len(), 1);
        assert!(diagnostics[0]
            .message
            .contains("assignment to undeclared Objective-C local"));
    }

    #[test]
    fn rejects_uninitialized_declaration() {
        let diagnostics = lint("int run(void) { int x; return x; }\n");
        assert_eq!(diagnostics.len(), 1);
        assert!(diagnostics[0].message.contains("="));
    }

    #[test]
    fn rejects_statements_before_autoreleasepool() {
        let diagnostics = lint("int run(void) { int x = 1; @autoreleasepool { return x; } }\n");
        assert_eq!(diagnostics.len(), 1);
        assert!(diagnostics[0].message.contains("return"));
    }

    #[test]
    fn rejects_statements_after_autoreleasepool() {
        let diagnostics = lint("int run(void) { @autoreleasepool { return 1; } int x = 2; }\n");
        assert_eq!(diagnostics.len(), 1);
        assert!(diagnostics[0].message.contains("function body"));
    }

    #[test]
    fn rejects_statement_after_return() {
        let diagnostics = lint("int run(void) { int x = 1; return x; x = 2; }\n");
        assert_eq!(diagnostics.len(), 1);
        assert!(diagnostics[0].message.contains("after"));
    }

    #[test]
    fn rejects_reserved_local_names() {
        let diagnostics = lint("int run(void) { int while = 1; return while; }\n");
        assert_eq!(diagnostics.len(), 1);
        assert!(diagnostics[0]
            .message
            .contains("unsupported Objective-C local name"));
    }

    #[test]
    fn formats_autoreleasepool_program() {
        assert_eq!(
            format("int run(){@autoreleasepool{int value=5+6*7;value=value-5;int other=value;return other;}}"),
            "int run(void) {\n    @autoreleasepool {\n        int value = 5 + 6 * 7;\n        value = value - 5;\n        int other = value;\n        return other;\n    }\n}\n"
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
