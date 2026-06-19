use std::collections::BTreeMap;

use language_core::{
    CompileOutput, Diagnostic, LanguageDocs, LanguageExample, LanguageFeature, LanguageInfo,
    LanguageLimitation, LanguageRuntimeContract, LimitationCategory, LimitationStatus,
    RuntimeExport, Span,
};

#[derive(Debug, Clone, PartialEq, Eq)]
enum TokenKind {
    Pub,
    Fn,
    Let,
    Mut,
    Return,
    If,
    Else,
    Ident(String),
    Number(i32),
    LParen,
    RParen,
    LBrace,
    RBrace,
    Semicolon,
    Arrow,
    Colon,
    Equals,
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
            id: "let-mut-assignment".to_owned(),
            title: "Let, assignment, and if".to_owned(),
            description: "Uses Rust comments, let bindings, mutable assignment, a statement if, and a final expression."
                .to_owned(),
            source: "pub fn main() -> i32 {\n    // Rust v3 supports statement-level if blocks.\n    let mut value: i32 = 40;\n    if value {\n        value = value + 2;\n    }\n    value\n}\n"
                .to_owned(),
            stdin: String::new(),
            expected_stdout: "42".to_owned(),
        },
    ]
}

fn language_docs() -> LanguageDocs {
    LanguageDocs {
        summary: "A compact Rust-to-WebAssembly compiler for one exported i32 function.".to_owned(),
        description: "Compiles a deliberately small Rust-shaped subset directly into a WebAssembly binary. The current slice accepts a single main or run function returning i32, i32 let bindings, assignments, statement-level if/else blocks, and a final tail expression or return statement."
            .to_owned(),
        features: vec![
            LanguageFeature {
                title: "Integer entry function".to_owned(),
                description: "Accepts fn main() -> i32, pub fn main() -> i32, or a run function with the same signature.".to_owned(),
            },
            LanguageFeature {
                title: "Integer expressions".to_owned(),
                description: "Supports decimal i32 literals, local identifiers, parentheses, unary plus/minus, and + - * / operators.".to_owned(),
            },
            LanguageFeature {
                title: "Local statements".to_owned(),
                description: "Supports initialized let bindings, optional mut, optional : i32 annotations, and assignment only to mutable locals.".to_owned(),
            },
            LanguageFeature {
                title: "Statement if blocks".to_owned(),
                description: "Supports if expr { ... } with optional else { ... } before the final result expression.".to_owned(),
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
                description: "Only a single main or run function returning i32 is accepted. If blocks are statement-only and cannot be used as tail expressions yet.".to_owned(),
                full_language_behavior: "Rust supports crates, modules, use items, attributes, visibility, patterns, statements, functions, closures, traits, impls, generics, macros, async, unsafe, and much more.".to_owned(),
                workaround: "Keep examples to one run function with i32 let bindings, assignments, statement if blocks, and one final result until later Rust passes add expression-if and richer items.".to_owned(),
            },
            LanguageLimitation {
                category: LimitationCategory::Types,
                status: LimitationStatus::Partial,
                title: "Only i32 arithmetic".to_owned(),
                description: "All locals and expression values are compiled as WebAssembly i32 operations.".to_owned(),
                full_language_behavior: "Rust has strict static typing, integer widths and signedness, inference, ownership, borrowing, lifetimes, traits, and checked debug arithmetic behavior.".to_owned(),
                workaround: "Use small i32 examples and avoid overflow-sensitive behavior or non-i32 annotations.".to_owned(),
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
    let mut c_source = "int main(void) {".to_owned();
    for statement in &parsed.body {
        emit_stmt_to_c(statement, &mut c_source);
    }
    c_source.push_str(" return ");
    c_source.push_str(&parsed.result.c_expr);
    c_source.push_str("; }");
    cmini::compile(&c_source)
}

fn emit_stmt_to_c(statement: &BodyStmt, output: &mut String) {
    match statement {
        BodyStmt::Let(declaration) => {
            output.push_str(" int ");
            output.push_str(&declaration.c_name);
            output.push_str(" = ");
            output.push_str(&declaration.c_expr);
            output.push(';');
        }
        BodyStmt::Assign(assignment) => {
            output.push(' ');
            output.push_str(&assignment.c_name);
            output.push_str(" = ");
            output.push_str(&assignment.c_expr);
            output.push(';');
        }
        BodyStmt::If {
            condition_c,
            then_branch,
            else_branch,
            ..
        } => {
            output.push_str(" if (");
            output.push_str(condition_c);
            output.push_str(") {");
            for statement in then_branch {
                emit_stmt_to_c(statement, output);
            }
            output.push_str(" }");
            if !else_branch.is_empty() {
                output.push_str(" else {");
                for statement in else_branch {
                    emit_stmt_to_c(statement, output);
                }
                output.push_str(" }");
            }
        }
    }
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
            let mut output = format!("{visibility}fn {}() -> i32 {{\n", parsed.function_name);
            for statement in &parsed.body {
                format_stmt(statement, 1, &mut output);
            }
            output.push_str("    ");
            output.push_str(&parsed.result.rust_expr);
            output.push_str("\n}\n");
            output
        }
        Err(_) => source.trim().to_owned() + "\n",
    }
}

fn format_stmt(statement: &BodyStmt, depth: usize, output: &mut String) {
    let indent = "    ".repeat(depth);
    match statement {
        BodyStmt::Let(declaration) => {
            let mutability = if declaration.is_mut { "mut " } else { "" };
            output.push_str(&indent);
            output.push_str("let ");
            output.push_str(mutability);
            output.push_str(&declaration.rust_name);
            output.push_str(": i32 = ");
            output.push_str(&declaration.rust_expr);
            output.push_str(";\n");
        }
        BodyStmt::Assign(assignment) => {
            output.push_str(&indent);
            output.push_str(&assignment.rust_name);
            output.push_str(" = ");
            output.push_str(&assignment.rust_expr);
            output.push_str(";\n");
        }
        BodyStmt::If {
            condition_rust,
            then_branch,
            else_branch,
            ..
        } => {
            output.push_str(&indent);
            output.push_str("if ");
            output.push_str(condition_rust);
            output.push_str(" {\n");
            for statement in then_branch {
                format_stmt(statement, depth + 1, output);
            }
            output.push_str(&indent);
            output.push('}');
            if else_branch.is_empty() {
                output.push('\n');
            } else {
                output.push_str(" else {\n");
                for statement in else_branch {
                    format_stmt(statement, depth + 1, output);
                }
                output.push_str(&indent);
                output.push_str("}\n");
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedFunction {
    is_pub: bool,
    function_name: String,
    body: Vec<BodyStmt>,
    result: FinalExpr,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum BodyStmt {
    Let(LetDecl),
    Assign(AssignStmt),
    If {
        condition_rust: String,
        condition_c: String,
        then_branch: Vec<BodyStmt>,
        else_branch: Vec<BodyStmt>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct LetDecl {
    rust_name: String,
    c_name: String,
    is_mut: bool,
    rust_expr: String,
    c_expr: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct LocalInfo {
    c_name: String,
    is_mut: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct AssignStmt {
    rust_name: String,
    c_name: String,
    rust_expr: String,
    c_expr: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FinalExpr {
    rust_expr: String,
    c_expr: String,
}

fn parse(source: &str) -> Result<ParsedFunction, Vec<Diagnostic>> {
    let tokens = tokenize(source)?;
    let mut parser = Parser {
        tokens,
        index: 0,
        locals: BTreeMap::new(),
    };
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
            '=' => TokenKind::Equals,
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
                    "let" => TokenKind::Let,
                    "mut" => TokenKind::Mut,
                    "return" => TokenKind::Return,
                    "if" => TokenKind::If,
                    "else" => TokenKind::Else,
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
    locals: BTreeMap<String, LocalInfo>,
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

        let mut body = Vec::new();
        let mut result = None;

        while !self.peek_kind_is(&TokenKind::RBrace) {
            if self.peek().is_none() {
                return Err(vec![Diagnostic::error(
                    "expected Rust function body",
                    self.previous_span(),
                )]);
            }

            if self.peek_kind_is(&TokenKind::Let) {
                body.push(BodyStmt::Let(self.parse_let_declaration()?));
                continue;
            }

            if self.peek_assignment_start() {
                body.push(BodyStmt::Assign(self.parse_assignment()?));
                continue;
            }

            if self.peek_kind_is(&TokenKind::If) {
                body.push(self.parse_if_statement()?);
                self.matches(&TokenKind::Semicolon);
                continue;
            }

            let has_return = self.matches(&TokenKind::Return);
            let expr_tokens = self.collect_expr_tokens()?;
            if has_return {
                self.expect(TokenKind::Semicolon, "expected ';' after return expression")?;
            } else {
                self.matches(&TokenKind::Semicolon);
            }

            result = Some(FinalExpr {
                rust_expr: format_rust_expr(&expr_tokens),
                c_expr: translate_expr_to_c(&expr_tokens, &self.locals)?,
            });
            break;
        }

        self.expect(TokenKind::RBrace, "expected '}' after function body")?;

        let Some(result) = result else {
            return Err(vec![Diagnostic::error(
                "expected final i32 expression in Rust function body",
                self.current_span(),
            )]);
        };

        Ok(ParsedFunction {
            is_pub,
            function_name,
            body,
            result,
        })
    }

    fn parse_let_declaration(&mut self) -> Result<LetDecl, Vec<Diagnostic>> {
        self.expect(TokenKind::Let, "expected let declaration")?;
        let is_mut = self.matches(&TokenKind::Mut);
        let (rust_name, name_span) = self.expect_local_ident("expected local name after let")?;
        if self.locals.contains_key(&rust_name) {
            return Err(vec![Diagnostic::error(
                format!("duplicate Rust local '{rust_name}'"),
                Some(name_span),
            )]);
        }
        if self.matches(&TokenKind::Colon) {
            self.expect_i32()?;
        }
        self.expect(TokenKind::Equals, "expected '=' in let declaration")?;
        let expr_tokens = self.collect_expr_tokens()?;
        self.expect(TokenKind::Semicolon, "expected ';' after let declaration")?;

        let c_name = format!("r{}", self.locals.len());
        let declaration = LetDecl {
            rust_name: rust_name.clone(),
            c_name: c_name.clone(),
            is_mut,
            rust_expr: format_rust_expr(&expr_tokens),
            c_expr: translate_expr_to_c(&expr_tokens, &self.locals)?,
        };
        self.locals.insert(rust_name, LocalInfo { c_name, is_mut });
        Ok(declaration)
    }

    fn parse_statement_in_block(&mut self) -> Result<BodyStmt, Vec<Diagnostic>> {
        if self.peek_assignment_start() {
            return self.parse_assignment().map(BodyStmt::Assign);
        }
        if self.peek_kind_is(&TokenKind::If) {
            let statement = self.parse_if_statement()?;
            self.matches(&TokenKind::Semicolon);
            return Ok(statement);
        }
        if self.peek_kind_is(&TokenKind::Let) {
            return Err(vec![Diagnostic::error(
                "let declarations inside if blocks are not supported yet",
                self.current_span(),
            )]);
        }
        if self.peek_kind_is(&TokenKind::Return) {
            return Err(vec![Diagnostic::error(
                "return inside if blocks is not supported yet",
                self.current_span(),
            )]);
        }
        Err(vec![Diagnostic::error(
            "expected assignment or if statement inside Rust if block",
            self.current_span(),
        )])
    }

    fn parse_if_statement(&mut self) -> Result<BodyStmt, Vec<Diagnostic>> {
        self.expect(TokenKind::If, "expected if")?;
        let condition_tokens = self.collect_expr_until_lbrace()?;
        self.expect(TokenKind::LBrace, "expected '{' after if condition")?;
        let then_branch = self.parse_statement_block()?;
        let else_branch = if self.matches(&TokenKind::Else) {
            self.expect(TokenKind::LBrace, "expected '{' after else")?;
            self.parse_statement_block()?
        } else {
            Vec::new()
        };

        Ok(BodyStmt::If {
            condition_rust: format_rust_expr(&condition_tokens),
            condition_c: translate_expr_to_c(&condition_tokens, &self.locals)?,
            then_branch,
            else_branch,
        })
    }

    fn parse_statement_block(&mut self) -> Result<Vec<BodyStmt>, Vec<Diagnostic>> {
        let mut statements = Vec::new();
        while !self.peek_kind_is(&TokenKind::RBrace) {
            if self.peek().is_none() {
                return Err(vec![Diagnostic::error(
                    "expected '}' after Rust if block",
                    self.previous_span(),
                )]);
            }
            statements.push(self.parse_statement_in_block()?);
        }
        self.expect(TokenKind::RBrace, "expected '}' after Rust if block")?;
        Ok(statements)
    }

    fn parse_assignment(&mut self) -> Result<AssignStmt, Vec<Diagnostic>> {
        let (rust_name, name_span) = self.expect_local_ident("expected assignment target")?;
        let Some(local) = self.locals.get(&rust_name).cloned() else {
            return Err(vec![Diagnostic::error(
                format!("assignment to undeclared Rust local '{rust_name}'"),
                Some(name_span),
            )]);
        };
        if !local.is_mut {
            return Err(vec![Diagnostic::error(
                format!("cannot assign to immutable Rust local '{rust_name}'"),
                Some(name_span),
            )]);
        }
        self.expect(TokenKind::Equals, "expected '=' in assignment")?;
        let expr_tokens = self.collect_expr_tokens()?;
        self.expect(TokenKind::Semicolon, "expected ';' after assignment")?;

        Ok(AssignStmt {
            rust_name,
            c_name: local.c_name,
            rust_expr: format_rust_expr(&expr_tokens),
            c_expr: translate_expr_to_c(&expr_tokens, &self.locals)?,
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

    fn collect_expr_until_lbrace(&mut self) -> Result<Vec<Token>, Vec<Diagnostic>> {
        let mut depth = 0usize;
        let mut expr_tokens = Vec::new();

        while let Some(token) = self.peek() {
            match token.kind {
                TokenKind::LBrace if depth == 0 => break,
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
                "expected condition expression after if",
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

    fn expect_local_ident(&mut self, message: &str) -> Result<(String, Span), Vec<Diagnostic>> {
        match self.advance() {
            Some(Token {
                kind: TokenKind::Ident(value),
                span,
                ..
            }) => Ok((value, span)),
            Some(token) => Err(vec![Diagnostic::error(message, Some(token.span))]),
            None => Err(vec![Diagnostic::error(message, self.previous_span())]),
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

    fn peek_kind_is(&self, kind: &TokenKind) -> bool {
        self.peek().is_some_and(|token| token.kind == *kind)
    }

    fn peek_assignment_start(&self) -> bool {
        matches!(
            (self.tokens.get(self.index), self.tokens.get(self.index + 1)),
            (
                Some(Token {
                    kind: TokenKind::Ident(_),
                    ..
                }),
                Some(Token {
                    kind: TokenKind::Equals,
                    ..
                })
            )
        )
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

fn translate_expr_to_c(
    tokens: &[Token],
    locals: &BTreeMap<String, LocalInfo>,
) -> Result<String, Vec<Diagnostic>> {
    validate_expr_syntax(tokens, "Rust", locals)?;
    let mut output = String::new();

    for token in tokens {
        match &token.kind {
            TokenKind::Number(_) => output.push_str(&token.text),
            TokenKind::LParen => output.push('('),
            TokenKind::RParen => output.push(')'),
            TokenKind::Plus => output.push('+'),
            TokenKind::Minus => output.push('-'),
            TokenKind::Star => output.push('*'),
            TokenKind::Slash => output.push('/'),
            TokenKind::Ident(value) => {
                let local = locals.get(value).expect("validated identifier");
                output.push_str(&local.c_name);
            }
            _ => {
                return Err(vec![Diagnostic::error(
                    "unsupported token in Rust expression",
                    Some(token.span.clone()),
                )]);
            }
        }
    }

    Ok(output)
}

fn validate_expr_syntax(
    tokens: &[Token],
    language: &str,
    locals: &BTreeMap<String, LocalInfo>,
) -> Result<(), Vec<Diagnostic>> {
    let mut expect_operand = true;
    let mut depth = 0usize;

    for token in tokens {
        match &token.kind {
            TokenKind::Number(_) | TokenKind::Ident(_) => {
                if !expect_operand {
                    return Err(vec![Diagnostic::error(
                        format!("expected operator before value in {language} expression"),
                        Some(token.span.clone()),
                    )]);
                }
                if let TokenKind::Ident(value) = &token.kind {
                    if !locals.contains_key(value) {
                        return Err(vec![Diagnostic::error(
                            format!("use of undeclared Rust local '{value}'"),
                            Some(token.span.clone()),
                        )]);
                    }
                }
                expect_operand = false;
            }
            TokenKind::LParen => {
                if !expect_operand {
                    return Err(vec![Diagnostic::error(
                        format!("expected operator before '(' in {language} expression"),
                        Some(token.span.clone()),
                    )]);
                }
                depth += 1;
            }
            TokenKind::RParen => {
                if expect_operand {
                    return Err(vec![Diagnostic::error(
                        format!("expected value before ')' in {language} expression"),
                        Some(token.span.clone()),
                    )]);
                }
                if depth == 0 {
                    return Err(vec![Diagnostic::error(
                        format!("unmatched ')' in {language} expression"),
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
                        format!("expected value before operator in {language} expression"),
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
            format!("unclosed '(' in {language} expression"),
            tokens.last().map(|token| token.span.clone()),
        )]);
    }

    if expect_operand {
        return Err(vec![Diagnostic::error(
            format!("expected value after operator in {language} expression"),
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
    fn accepts_let_bindings_and_identifier_expressions() {
        let output =
            compile("fn main() -> i32 { let x = 40; let y: i32 = 2; x + y }").expect("compile");
        wasmparser::Validator::new()
            .validate_all(&output.wasm)
            .expect("valid wasm");
        assert!(output.metadata.wasm_bytes > 0);
    }

    #[test]
    fn accepts_mutable_assignments_and_return() {
        compile("fn main() -> i32 { let mut x: i32 = 40; x = x + 2; return x; }").expect("compile");
    }

    #[test]
    fn accepts_if_else_assigning_mutable_local() {
        let output = compile(
            "fn main() -> i32 { let mut x = 0; let flag = 1; if flag { x = 42; } else { x = 0; } x }",
        )
        .expect("compile");
        wasmparser::Validator::new()
            .validate_all(&output.wasm)
            .expect("valid wasm");
        assert!(output.metadata.instructions >= 10);
    }

    #[test]
    fn accepts_if_without_else_and_nested_if() {
        compile("fn main() -> i32 { let mut x = 0; if 1 { if x + 1 { x = 42; } } return x; }")
            .expect("compile");
    }

    #[test]
    fn preserves_interleaved_statement_order() {
        compile("fn main() -> i32 { let mut x = 1; x = 2; let y = x; y }").expect("compile");
        assert_eq!(
            format("fn main()->i32{let mut x=1;x=2;let y=x;y}"),
            "fn main() -> i32 {\n    let mut x: i32 = 1;\n    x = 2;\n    let y: i32 = x;\n    y\n}\n"
        );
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
    fn rejects_use_before_declaration() {
        let diagnostics = lint("fn main() -> i32 { let x = y + 1; x }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("undeclared"));
    }

    #[test]
    fn rejects_duplicate_local_declaration() {
        let diagnostics = lint("fn main() -> i32 { let x = 1; let x = 2; x }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("duplicate"));
    }

    #[test]
    fn rejects_assignment_to_undeclared_local() {
        let diagnostics = lint("fn main() -> i32 { x = 2; x }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("undeclared"));
    }

    #[test]
    fn rejects_assignment_to_immutable_local() {
        let diagnostics = lint("fn main() -> i32 { let x = 1; x = 2; x }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("immutable"));
    }

    #[test]
    fn rejects_assignment_to_immutable_local_inside_if() {
        let diagnostics = lint("fn main() -> i32 { let x = 1; if x { x = 2; } x }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("immutable"));
    }

    #[test]
    fn rejects_let_and_return_inside_if_blocks() {
        let diagnostics = lint("fn main() -> i32 { let x = 1; if x { let y = 2; } x }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("let declarations"));

        let diagnostics = lint("fn main() -> i32 { let x = 1; if x { return x; } x }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("return inside if"));
    }

    #[test]
    fn rejects_tail_expression_if() {
        let diagnostics = lint("fn main() -> i32 { if 1 { 2 } else { 3 } }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("expected assignment or if"));
    }

    #[test]
    fn rejects_unsupported_type_annotation() {
        let diagnostics = lint("fn main() -> i32 { let x: u32 = 1; x }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("i32"));
    }

    #[test]
    fn rejects_statement_after_return() {
        let diagnostics = lint("fn main() -> i32 { return 1; let x = 2; x }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("}"));
    }

    #[test]
    fn formats_supported_functions() {
        assert_eq!(
            format("pub fn run()->i32{return 5+6*7;}"),
            "pub fn run() -> i32 {\n    5 + 6 * 7\n}\n"
        );
        assert_eq!(
            format("fn main()->i32{let mut x=40;x=x+2;return x;}"),
            "fn main() -> i32 {\n    let mut x: i32 = 40;\n    x = x + 2;\n    x\n}\n"
        );
        assert_eq!(
            format("fn main()->i32{let mut x=0;if x{x=x+1;}else{if 1{x=42;}}x}"),
            "fn main() -> i32 {\n    let mut x: i32 = 0;\n    if x {\n        x = x + 1;\n    } else {\n        if 1 {\n            x = 42;\n        }\n    }\n    x\n}\n"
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
