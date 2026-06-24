use std::collections::BTreeMap;

use language_core::{
    CompileOutput, Diagnostic, LanguageDocs, LanguageExample, LanguageFeature, LanguageInfo,
    LanguageLimitation, LanguageRuntimeContract, LimitationCategory, LimitationStatus,
    RuntimeExport, Span,
};

#[derive(Debug, Clone, PartialEq, Eq)]
enum TokenKind {
    Package,
    Func,
    Var,
    Return,
    If,
    Else,
    Ident(String),
    Number(i32),
    LParen,
    RParen,
    LBrace,
    RBrace,
    Plus,
    Minus,
    Star,
    Slash,
    Colon,
    Equals,
    Define,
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
        id: "go".to_owned(),
        name: "Go".to_owned(),
        extensions: vec!["go".to_owned()],
        capabilities: vec!["compile".to_owned(), "format".to_owned(), "lint".to_owned()],
        docs: language_docs(),
    }
}

pub fn examples() -> Vec<LanguageExample> {
    vec![
        LanguageExample {
            id: "return-42".to_owned(),
            title: "Return 42".to_owned(),
            description: "A minimal Go package with a main function returning an integer."
                .to_owned(),
            source: "package main\n\nfunc main() int {\n    return 42\n}\n".to_owned(),
            stdin: String::new(),
            expected_stdout: "42".to_owned(),
        },
        LanguageExample {
            id: "locals-and-assignment".to_owned(),
            title: "Locals, assignment, and if".to_owned(),
            description: "Uses Go comments, short declarations, assignment, a statement if, and identifier expressions."
                .to_owned(),
            source: "package main\n\nfunc run() int {\n    // Go v3 supports statement if blocks.\n    value := 40\n    if value {\n        value = value + 2\n    }\n    return value\n}\n"
                .to_owned(),
            stdin: String::new(),
            expected_stdout: "42".to_owned(),
        },
    ]
}

fn language_docs() -> LanguageDocs {
    LanguageDocs {
        summary: "A compact Go-to-WebAssembly compiler for one package and one i32-returning function."
            .to_owned(),
        description: "Compiles a deliberately small Go subset directly into a WebAssembly binary. The current slice accepts package main, a single func main() int or func run() int, integer locals and assignments, statement-level if/else blocks, and one final return expression."
            .to_owned(),
        features: vec![
            LanguageFeature {
                title: "Package main entry".to_owned(),
                description: "Accepts exactly package main and one func main() int or func run() int definition.".to_owned(),
            },
            LanguageFeature {
                title: "Integer expressions".to_owned(),
                description: "Supports decimal i32 literals, local identifiers, parentheses, unary plus/minus, and + - * / operators.".to_owned(),
            },
            LanguageFeature {
                title: "Local statements".to_owned(),
                description: "Supports var x int = expr, x := expr, and x = expr statements before the final return.".to_owned(),
            },
            LanguageFeature {
                title: "Statement if blocks".to_owned(),
                description: "Supports if expr { ... } with optional else { ... } before the final return.".to_owned(),
            },
            LanguageFeature {
                title: "Go comments".to_owned(),
                description: "Supports // line comments and /* block comments */ before compiling.".to_owned(),
            },
        ],
        limitations: vec![
            LanguageLimitation {
                category: LimitationCategory::Syntax,
                status: LimitationStatus::Partial,
                title: "One package and one function".to_owned(),
                description: "Only package main with one main or run function returning int is accepted. If blocks are statement-only and cannot contain declarations or returns yet.".to_owned(),
                full_language_behavior: "Go supports imports, declarations, statements, multiple files per package, packages, methods, interfaces, generics, goroutines, defer, and more.".to_owned(),
                workaround: "Keep examples to one package main file with integer locals, assignments, statement if blocks, and one final return until later Go passes add broader statements and declarations.".to_owned(),
            },
            LanguageLimitation {
                category: LimitationCategory::Types,
                status: LimitationStatus::Partial,
                title: "Only int-shaped i32 arithmetic".to_owned(),
                description: "All locals and expression values are compiled as WebAssembly i32 operations.".to_owned(),
                full_language_behavior: "Go has target-dependent int width, untyped constants, additional numeric types, conversions, overflow rules, and full static typing.".to_owned(),
                workaround: "Use small integer examples that fit signed 32-bit arithmetic.".to_owned(),
            },
            LanguageLimitation {
                category: LimitationCategory::Tooling,
                status: LimitationStatus::Unsupported,
                title: "No imports, modules, or standard library".to_owned(),
                description: "The compiler does not implement imports, packages beyond main, modules, gofmt, or standard library calls yet.".to_owned(),
                full_language_behavior: "Practical Go compilation normally includes module resolution, packages, the standard library, build tags, toolchain metadata, and target-specific runtime support.".to_owned(),
                workaround: "Use pure return-value examples for now.".to_owned(),
            },
        ],
        examples: examples(),
        runtime: LanguageRuntimeContract {
            description: "Generated modules export a run function that evaluates the source main or run body and returns its i32 result.".to_owned(),
            exports: vec![RuntimeExport {
                name: "run".to_owned(),
                signature: "() -> i32".to_owned(),
                description: "Runs the compiled Go subset function body and returns its i32 value.".to_owned(),
            }],
            input: "No stdin is read in the current Go subset.".to_owned(),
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
        BodyStmt::Decl(declaration) => {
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
            let mut output = format!("package main\n\nfunc {}() int {{\n", parsed.function_name);
            for statement in &parsed.body {
                format_stmt(statement, 1, &mut output);
            }
            output.push_str("    return ");
            output.push_str(&parsed.result.go_expr);
            output.push_str("\n}\n");
            output
        }
        Err(_) => source.trim().to_owned() + "\n",
    }
}

fn format_stmt(statement: &BodyStmt, depth: usize, output: &mut String) {
    let indent = "    ".repeat(depth);
    match statement {
        BodyStmt::Decl(declaration) => {
            output.push_str(&indent);
            if declaration.is_short {
                output.push_str(&declaration.go_name);
                output.push_str(" := ");
            } else {
                output.push_str("var ");
                output.push_str(&declaration.go_name);
                output.push_str(" int = ");
            }
            output.push_str(&declaration.go_expr);
            output.push('\n');
        }
        BodyStmt::Assign(assignment) => {
            output.push_str(&indent);
            output.push_str(&assignment.go_name);
            output.push_str(" = ");
            output.push_str(&assignment.go_expr);
            output.push('\n');
        }
        BodyStmt::If {
            condition_go,
            then_branch,
            else_branch,
            ..
        } => {
            output.push_str(&indent);
            output.push_str("if ");
            output.push_str(condition_go);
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
    function_name: String,
    body: Vec<BodyStmt>,
    result: ReturnStmt,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum BodyStmt {
    Decl(DeclStmt),
    Assign(AssignStmt),
    If {
        condition_go: String,
        condition_c: String,
        then_branch: Vec<BodyStmt>,
        else_branch: Vec<BodyStmt>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct DeclStmt {
    go_name: String,
    c_name: String,
    is_short: bool,
    go_expr: String,
    c_expr: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct AssignStmt {
    go_name: String,
    c_name: String,
    go_expr: String,
    c_expr: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ReturnStmt {
    go_expr: String,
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
            "unexpected tokens after Go function",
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
            if ch == '\n' {
                insert_semicolon_if_needed(&mut tokens, offset);
            }
            continue;
        }

        match ch {
            '/' if chars.peek().is_some_and(|(_, next)| *next == '/') => {
                chars.next();
                for (_, comment_ch) in chars.by_ref() {
                    if comment_ch == '\n' {
                        insert_semicolon_if_needed(&mut tokens, offset);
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
            '+' => TokenKind::Plus,
            '-' => TokenKind::Minus,
            '*' => TokenKind::Star,
            '/' => TokenKind::Slash,
            ':' => {
                if let Some((_, '=')) = chars.peek().copied() {
                    chars.next();
                    tokens.push(Token {
                        kind: TokenKind::Define,
                        span: Span {
                            start,
                            end: start + 2,
                        },
                        text: ":=".to_owned(),
                    });
                    continue;
                }
                TokenKind::Colon
            }
            '=' => TokenKind::Equals,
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
                    "package" => TokenKind::Package,
                    "func" => TokenKind::Func,
                    "var" => TokenKind::Var,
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

fn insert_semicolon_if_needed(tokens: &mut Vec<Token>, offset: usize) {
    let should_insert = tokens.last().is_some_and(|token| {
        matches!(
            token.kind,
            TokenKind::Ident(_) | TokenKind::Number(_) | TokenKind::RParen | TokenKind::RBrace
        )
    });
    if should_insert {
        tokens.push(Token {
            kind: TokenKind::Semicolon,
            span: Span {
                start: offset,
                end: offset,
            },
            text: ";".to_owned(),
        });
    }
}

struct Parser {
    tokens: Vec<Token>,
    index: usize,
    locals: BTreeMap<String, LocalInfo>,
}

impl Parser {
    fn parse_file(&mut self) -> Result<ParsedFunction, Vec<Diagnostic>> {
        self.expect(TokenKind::Package, "expected package declaration")?;
        self.expect_ident("main", "expected 'main' package")?;
        self.skip_semicolons();
        self.expect(TokenKind::Func, "expected func declaration")?;
        let function_name = self.expect_entry_ident()?;
        self.expect(TokenKind::LParen, "expected '(' after function name")?;
        self.expect(TokenKind::RParen, "expected ')' after function parameters")?;
        self.expect_int_type()?;
        self.expect(TokenKind::LBrace, "expected '{' before function body")?;

        let mut body = Vec::new();
        let result = loop {
            self.skip_semicolons();
            if self.peek_kind_is(&TokenKind::RBrace) {
                return Err(vec![Diagnostic::error(
                    "expected return statement",
                    self.current_span(),
                )]);
            }
            if self.peek_kind_is(&TokenKind::Var) {
                body.push(BodyStmt::Decl(self.parse_var_declaration()?));
                continue;
            }
            if self.peek_short_declaration_start() {
                body.push(BodyStmt::Decl(self.parse_short_declaration()?));
                continue;
            }
            if self.peek_assignment_start() {
                body.push(BodyStmt::Assign(self.parse_assignment()?));
                continue;
            }
            if self.peek_kind_is(&TokenKind::If) {
                body.push(self.parse_if_statement()?);
                self.skip_semicolons();
                continue;
            }
            self.expect(TokenKind::Return, "expected return statement")?;
            let expr_tokens = self.collect_expr_tokens()?;
            self.matches(&TokenKind::Semicolon);
            break ReturnStmt {
                go_expr: format_go_expr(&expr_tokens),
                c_expr: translate_expr_to_c(&expr_tokens, &self.locals)?,
            };
        };

        self.skip_semicolons();
        self.expect(TokenKind::RBrace, "expected '}' after function body")?;
        self.skip_semicolons();

        Ok(ParsedFunction {
            function_name,
            body,
            result,
        })
    }

    fn parse_var_declaration(&mut self) -> Result<DeclStmt, Vec<Diagnostic>> {
        self.expect(TokenKind::Var, "expected var declaration")?;
        let (go_name, name_span) = self.expect_local_ident("expected local name after var")?;
        if self.locals.contains_key(&go_name) {
            return Err(vec![Diagnostic::error(
                format!("duplicate Go local '{go_name}'"),
                Some(name_span),
            )]);
        }
        self.expect_int_type()?;
        self.expect(TokenKind::Equals, "expected '=' in var declaration")?;
        let expr_tokens = self.collect_expr_tokens()?;
        self.expect_statement_end("expected statement terminator after var declaration")?;
        self.finish_declaration(go_name, false, expr_tokens)
    }

    fn parse_short_declaration(&mut self) -> Result<DeclStmt, Vec<Diagnostic>> {
        let (go_name, name_span) = self.expect_local_ident("expected short declaration target")?;
        if self.locals.contains_key(&go_name) {
            return Err(vec![Diagnostic::error(
                format!("duplicate Go local '{go_name}'"),
                Some(name_span),
            )]);
        }
        self.expect(TokenKind::Define, "expected ':=' in short declaration")?;
        let expr_tokens = self.collect_expr_tokens()?;
        self.expect_statement_end("expected statement terminator after short declaration")?;
        self.finish_declaration(go_name, true, expr_tokens)
    }

    fn finish_declaration(
        &mut self,
        go_name: String,
        is_short: bool,
        expr_tokens: Vec<Token>,
    ) -> Result<DeclStmt, Vec<Diagnostic>> {
        let c_name = format!("g{}", self.locals.len());
        let declaration = DeclStmt {
            go_name: go_name.clone(),
            c_name: c_name.clone(),
            is_short,
            go_expr: format_go_expr(&expr_tokens),
            c_expr: translate_expr_to_c(&expr_tokens, &self.locals)?,
        };
        self.locals.insert(go_name, LocalInfo { c_name });
        Ok(declaration)
    }

    fn parse_assignment(&mut self) -> Result<AssignStmt, Vec<Diagnostic>> {
        let (go_name, name_span) = self.expect_local_ident("expected assignment target")?;
        let Some(local) = self.locals.get(&go_name).cloned() else {
            return Err(vec![Diagnostic::error(
                format!("assignment to undeclared Go local '{go_name}'"),
                Some(name_span),
            )]);
        };
        self.expect(TokenKind::Equals, "expected '=' in assignment")?;
        let expr_tokens = self.collect_expr_tokens()?;
        self.expect_statement_end("expected statement terminator after assignment")?;

        Ok(AssignStmt {
            go_name,
            c_name: local.c_name,
            go_expr: format_go_expr(&expr_tokens),
            c_expr: translate_expr_to_c(&expr_tokens, &self.locals)?,
        })
    }

    fn parse_statement_in_block(&mut self) -> Result<BodyStmt, Vec<Diagnostic>> {
        self.skip_semicolons();
        if self.peek_assignment_start() {
            return self.parse_assignment().map(BodyStmt::Assign);
        }
        if self.peek_kind_is(&TokenKind::If) {
            let statement = self.parse_if_statement()?;
            self.skip_semicolons();
            return Ok(statement);
        }
        if self.peek_kind_is(&TokenKind::Var) || self.peek_short_declaration_start() {
            return Err(vec![Diagnostic::error(
                "declarations inside if blocks are not supported yet",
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
            "expected assignment or if statement inside Go if block",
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
            condition_go: format_go_expr(&condition_tokens),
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
                    "expected '}' after Go if block",
                    self.previous_span(),
                )]);
            }
            statements.push(self.parse_statement_in_block()?);
        }
        self.expect(TokenKind::RBrace, "expected '}' after Go if block")?;
        Ok(statements)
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
                "expected int expression in function body",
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

    fn expect_int_type(&mut self) -> Result<(), Vec<Diagnostic>> {
        match self.advance() {
            Some(Token {
                kind: TokenKind::Ident(value),
                span,
                ..
            }) if value == "int" => {
                if let Some(Token {
                    kind: TokenKind::Ident(_),
                    span,
                    ..
                }) = self.peek()
                {
                    return Err(vec![Diagnostic::error(
                        "function parameters are not supported in this Go subset",
                        Some(span.clone()),
                    )]);
                }
                let _ = span;
                Ok(())
            }
            Some(token) => Err(vec![Diagnostic::error(
                "expected int return type",
                Some(token.span),
            )]),
            None => Err(vec![Diagnostic::error(
                "expected int return type",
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

    fn expect_ident(&mut self, expected: &str, message: &str) -> Result<(), Vec<Diagnostic>> {
        match self.advance() {
            Some(Token {
                kind: TokenKind::Ident(value),
                ..
            }) if value == expected => Ok(()),
            Some(token) => Err(vec![Diagnostic::error(message, Some(token.span))]),
            None => Err(vec![Diagnostic::error(message, self.previous_span())]),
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

    fn expect_statement_end(&mut self, message: &str) -> Result<(), Vec<Diagnostic>> {
        if self.matches(&TokenKind::Semicolon) || self.peek_kind_is(&TokenKind::RBrace) {
            Ok(())
        } else {
            Err(vec![Diagnostic::error(message, self.current_span())])
        }
    }

    fn skip_semicolons(&mut self) {
        while self.matches(&TokenKind::Semicolon) {}
    }

    fn peek_kind_is(&self, kind: &TokenKind) -> bool {
        self.peek().is_some_and(|token| token.kind == *kind)
    }

    fn peek_short_declaration_start(&self) -> bool {
        matches!(
            (self.tokens.get(self.index), self.tokens.get(self.index + 1)),
            (
                Some(Token {
                    kind: TokenKind::Ident(_),
                    ..
                }),
                Some(Token {
                    kind: TokenKind::Define,
                    ..
                })
            )
        )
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

fn format_go_expr(tokens: &[Token]) -> String {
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
    validate_expr_syntax(tokens, "Go", locals)?;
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
                    "unsupported token in Go expression",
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
                            format!("use of undeclared Go local '{value}'"),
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
    fn compiles_minimal_main_to_valid_wasm() {
        let output =
            compile("package main\n\nfunc main() int {\n    return 42\n}\n").expect("compile");
        wasmparser::Validator::new()
            .validate_all(&output.wasm)
            .expect("valid wasm");
        assert_eq!(output.diagnostics, Vec::new());
        assert!(output.metadata.wasm_bytes > 0);
    }

    #[test]
    fn accepts_run_with_comments_and_precedence() {
        let output = compile(
            "package main\n\n/* keep it tiny */\nfunc run() int {\n    // arithmetic works\n    return -(5 + 6) * 7 / 11\n}\n",
        )
        .expect("compile");
        assert!(output.metadata.instructions >= 5);
    }

    #[test]
    fn accepts_var_declarations_assignments_and_identifiers() {
        let output = compile(
            "package main\n\nfunc main() int {\n    var x int = 40\n    var y int = 2\n    x = x + y\n    return x\n}\n",
        )
        .expect("compile");
        wasmparser::Validator::new()
            .validate_all(&output.wasm)
            .expect("valid wasm");
        assert!(output.metadata.wasm_bytes > 0);
    }

    #[test]
    fn accepts_short_declarations_and_preserves_statement_order() {
        compile("package main\n\nfunc main() int {\n    x := 1\n    x = 2\n    y := x\n    return y\n}\n")
            .expect("compile");
    }

    #[test]
    fn accepts_if_else_assigning_local() {
        let output = compile(
            "package main\n\nfunc main() int {\n    value := 40\n    if value {\n        value = value + 2\n    } else {\n        value = 0\n    }\n    return value\n}\n",
        )
        .expect("compile");
        wasmparser::Validator::new()
            .validate_all(&output.wasm)
            .expect("valid wasm");
        assert!(output.metadata.instructions >= 10);
    }

    #[test]
    fn accepts_if_without_else_and_nested_if() {
        compile(
            "package main\n\nfunc main() int {\n    value := 0\n    if 1 {\n        if value + 1 {\n            value = 42\n        }\n    }\n    return value\n}\n",
        )
        .expect("compile");
    }

    #[test]
    fn rejects_non_main_package() {
        let diagnostics = lint("package tools\n\nfunc main() int { return 1 }\n");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("package"));
    }

    #[test]
    fn rejects_malformed_expression() {
        let diagnostics = lint("package main\n\nfunc main() int { return 1 2 }\n");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("operator"));
    }

    #[test]
    fn rejects_use_before_declaration() {
        let diagnostics = lint("package main\n\nfunc main() int { x := y + 1; return x }\n");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("undeclared"));
    }

    #[test]
    fn rejects_duplicate_local_declaration() {
        let diagnostics =
            lint("package main\n\nfunc main() int { x := 1; var x int = 2; return x }\n");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("duplicate"));
    }

    #[test]
    fn rejects_assignment_to_undeclared_local() {
        let diagnostics = lint("package main\n\nfunc main() int { x = 2; return x }\n");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("undeclared"));
    }

    #[test]
    fn rejects_statement_after_return() {
        let diagnostics = lint("package main\n\nfunc main() int { return 1; x := 2; return x }\n");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("}"));
    }

    #[test]
    fn rejects_declarations_and_return_inside_if_blocks() {
        let diagnostics =
            lint("package main\n\nfunc main() int { x := 1; if x { y := 2 }; return x }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("declarations inside if"));

        let diagnostics =
            lint("package main\n\nfunc main() int { x := 1; if x { return x }; return x }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("return inside if"));
    }

    #[test]
    fn rejects_else_on_new_line_after_inserted_semicolon() {
        let diagnostics = lint(
            "package main\n\nfunc main() int {\n    x := 1\n    if x {\n        x = 2\n    }\n    else {\n        x = 3\n    }\n    return x\n}\n",
        );
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("return"));
    }

    #[test]
    fn rejects_return_only_if_branch_body() {
        let diagnostics = lint("package main\n\nfunc main() int { if 1 { 2 }; return 0 }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("expected assignment or if"));
    }

    #[test]
    fn formats_supported_programs() {
        assert_eq!(
            format("package main\nfunc run() int{return 5+6*7}\n"),
            "package main\n\nfunc run() int {\n    return 5 + 6 * 7\n}\n"
        );
        assert_eq!(
            format("package main\nfunc main() int{x:=1;x=2;var y int=x;return y}\n"),
            "package main\n\nfunc main() int {\n    x := 1\n    x = 2\n    var y int = x\n    return y\n}\n"
        );
        assert_eq!(
            format("package main\nfunc main() int{x:=1;if x{x=x+1}else{if 1{x=42}}return x}\n"),
            "package main\n\nfunc main() int {\n    x := 1\n    if x {\n        x = x + 1\n    } else {\n        if 1 {\n            x = 42\n        }\n    }\n    return x\n}\n"
        );
    }

    #[test]
    fn language_info_examples_compile() {
        let info = language_info();
        assert_eq!(info.id, "go");
        assert!(!info.docs.examples.is_empty());
        serde_json::to_string(&info).expect("language info serializes");

        for example in examples() {
            compile(&example.source).expect("example compiles");
        }
    }
}
