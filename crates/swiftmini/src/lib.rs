use std::collections::BTreeMap;

use language_core::{
    CompileOutput, Diagnostic, LanguageDocs, LanguageExample, LanguageFeature, LanguageInfo,
    LanguageLimitation, LanguageRuntimeContract, LimitationCategory, LimitationStatus,
    RuntimeExport, Span,
};

#[derive(Debug, Clone, PartialEq, Eq)]
enum TokenKind {
    Func,
    Let,
    Var,
    Return,
    If,
    Else,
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
    Colon,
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
            id: "locals-and-assignment".to_owned(),
            title: "Locals, assignment, and if".to_owned(),
            description: "Uses Swift comments, local bindings, mutable assignment, a statement if, and a final expression."
                .to_owned(),
            source: "func run() -> Int32 {\n    // Swift v3 supports statement if blocks.\n    var value: Int32 = 40\n    if value {\n        value = value + 2\n    }\n    value\n}\n"
                .to_owned(),
            stdin: String::new(),
            expected_stdout: "42".to_owned(),
        },
    ]
}

fn language_docs() -> LanguageDocs {
    LanguageDocs {
        summary: "A compact Swift-to-WebAssembly compiler for one Int32-returning function."
            .to_owned(),
        description: "Compiles a deliberately small Swift subset directly into a WebAssembly binary. The current slice accepts a single func main() -> Int32 or func run() -> Int32 body with Int32 locals, assignment to var locals, statement-level if/else blocks, and a final return expression or tail expression."
            .to_owned(),
        features: vec![
            LanguageFeature {
                title: "Integer entry function".to_owned(),
                description: "Accepts one func main() -> Int32 or func run() -> Int32 definition.".to_owned(),
            },
            LanguageFeature {
                title: "Integer expressions".to_owned(),
                description: "Supports decimal i32 literals, local identifiers, parentheses, unary plus/minus, and + - * / operators.".to_owned(),
            },
            LanguageFeature {
                title: "Local statements".to_owned(),
                description: "Supports let and var locals with optional : Int32 annotations, plus assignment to var locals.".to_owned(),
            },
            LanguageFeature {
                title: "Statement if blocks".to_owned(),
                description: "Supports if expr { ... } with optional else { ... } before the final result.".to_owned(),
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
                description: "Only one main or run function returning Int32 is accepted. If blocks are statement-only and currently use Int32 truthiness rather than Swift Bool conditions.".to_owned(),
                full_language_behavior: "Swift supports modules, imports, declarations, statements, multiple source files, protocols, extensions, generics, async functions, closures, classes, structs, enums, and more.".to_owned(),
                workaround: "Keep examples to one function with Int32 locals, assignments, statement if blocks, and one final result until later Swift passes add Bool conditions and richer declarations.".to_owned(),
            },
            LanguageLimitation {
                category: LimitationCategory::Types,
                status: LimitationStatus::Partial,
                title: "Only Int32 arithmetic".to_owned(),
                description: "All locals and expression values are compiled as WebAssembly i32 operations.".to_owned(),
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
            let mut output = format!("func {}() -> Int32 {{\n", parsed.function_name);
            for statement in &parsed.body {
                format_stmt(statement, 1, &mut output);
            }
            output.push_str("    ");
            if parsed.result.is_return {
                output.push_str("return ");
            }
            output.push_str(&parsed.result.swift_expr);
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
            output.push_str(if declaration.is_var { "var " } else { "let " });
            output.push_str(&declaration.swift_name);
            output.push_str(": Int32 = ");
            output.push_str(&declaration.swift_expr);
            output.push('\n');
        }
        BodyStmt::Assign(assignment) => {
            output.push_str(&indent);
            output.push_str(&assignment.swift_name);
            output.push_str(" = ");
            output.push_str(&assignment.swift_expr);
            output.push('\n');
        }
        BodyStmt::If {
            condition_swift,
            then_branch,
            else_branch,
            ..
        } => {
            output.push_str(&indent);
            output.push_str("if ");
            output.push_str(condition_swift);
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
    result: FinalExpr,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum BodyStmt {
    Decl(DeclStmt),
    Assign(AssignStmt),
    If {
        condition_swift: String,
        condition_c: String,
        then_branch: Vec<BodyStmt>,
        else_branch: Vec<BodyStmt>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct DeclStmt {
    swift_name: String,
    c_name: String,
    is_var: bool,
    swift_expr: String,
    c_expr: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct AssignStmt {
    swift_name: String,
    c_name: String,
    swift_expr: String,
    c_expr: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FinalExpr {
    is_return: bool,
    swift_expr: String,
    c_expr: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct LocalInfo {
    c_name: String,
    is_var: bool,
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
            ':' => TokenKind::Colon,
            '=' => TokenKind::Equals,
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
                    "let" => TokenKind::Let,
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
        self.expect(TokenKind::Func, "expected func declaration")?;
        let function_name = self.expect_entry_ident()?;
        self.expect(TokenKind::LParen, "expected '(' after function name")?;
        self.expect(TokenKind::RParen, "expected ')' after function parameters")?;
        self.expect(TokenKind::Arrow, "expected '->' return type")?;
        self.expect_int_type()?;
        self.expect(TokenKind::LBrace, "expected '{' before function body")?;

        let mut body = Vec::new();
        let result = loop {
            self.skip_semicolons();
            if self.peek_kind_is(&TokenKind::RBrace) {
                return Err(vec![Diagnostic::error(
                    "expected Int32 expression in function body",
                    self.current_span(),
                )]);
            }
            if self.peek_kind_is(&TokenKind::Let) || self.peek_kind_is(&TokenKind::Var) {
                body.push(BodyStmt::Decl(self.parse_declaration()?));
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

            let is_return = self.matches(&TokenKind::Return);
            let expr_tokens = self.collect_expr_tokens()?;
            self.matches(&TokenKind::Semicolon);
            break FinalExpr {
                is_return,
                swift_expr: format_swift_expr(&expr_tokens),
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

    fn parse_declaration(&mut self) -> Result<DeclStmt, Vec<Diagnostic>> {
        let is_var = if self.matches(&TokenKind::Var) {
            true
        } else {
            self.expect(TokenKind::Let, "expected let or var declaration")?;
            false
        };
        let (swift_name, name_span) = self.expect_local_ident("expected local name")?;
        if self.locals.contains_key(&swift_name) {
            return Err(vec![Diagnostic::error(
                format!("duplicate Swift local '{swift_name}'"),
                Some(name_span),
            )]);
        }
        if self.matches(&TokenKind::Colon) {
            self.expect_int_type()?;
        }
        self.expect(TokenKind::Equals, "expected '=' in local declaration")?;
        let expr_tokens = self.collect_expr_tokens()?;
        self.expect_statement_end("expected statement terminator after declaration")?;

        let c_name = format!("s{}", self.locals.len());
        let declaration = DeclStmt {
            swift_name: swift_name.clone(),
            c_name: c_name.clone(),
            is_var,
            swift_expr: format_swift_expr(&expr_tokens),
            c_expr: translate_expr_to_c(&expr_tokens, &self.locals)?,
        };
        self.locals.insert(swift_name, LocalInfo { c_name, is_var });
        Ok(declaration)
    }

    fn parse_assignment(&mut self) -> Result<AssignStmt, Vec<Diagnostic>> {
        let (swift_name, name_span) = self.expect_local_ident("expected assignment target")?;
        let Some(local) = self.locals.get(&swift_name).cloned() else {
            return Err(vec![Diagnostic::error(
                format!("assignment to undeclared Swift local '{swift_name}'"),
                Some(name_span),
            )]);
        };
        if !local.is_var {
            return Err(vec![Diagnostic::error(
                format!("cannot assign to immutable Swift local '{swift_name}'"),
                Some(name_span),
            )]);
        }
        self.expect(TokenKind::Equals, "expected '=' in assignment")?;
        let expr_tokens = self.collect_expr_tokens()?;
        self.expect_statement_end("expected statement terminator after assignment")?;

        Ok(AssignStmt {
            swift_name,
            c_name: local.c_name,
            swift_expr: format_swift_expr(&expr_tokens),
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
        if self.peek_kind_is(&TokenKind::Let) || self.peek_kind_is(&TokenKind::Var) {
            return Err(vec![Diagnostic::error(
                "let or var declarations inside if blocks are not supported yet",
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
            "expected assignment or if statement inside Swift if block",
            self.current_span(),
        )])
    }

    fn parse_if_statement(&mut self) -> Result<BodyStmt, Vec<Diagnostic>> {
        self.expect(TokenKind::If, "expected if")?;
        let condition_tokens = self.collect_expr_until_lbrace()?;
        self.expect(TokenKind::LBrace, "expected '{' after if condition")?;
        let then_branch = self.parse_statement_block()?;
        self.skip_semicolons();
        let else_branch = if self.matches(&TokenKind::Else) {
            self.expect(TokenKind::LBrace, "expected '{' after else")?;
            self.parse_statement_block()?
        } else {
            Vec::new()
        };

        Ok(BodyStmt::If {
            condition_swift: format_swift_expr(&condition_tokens),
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
                    "expected '}' after Swift if block",
                    self.previous_span(),
                )]);
            }
            statements.push(self.parse_statement_in_block()?);
        }
        self.expect(TokenKind::RBrace, "expected '}' after Swift if block")?;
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
                "expected Int32 expression in function body",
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

fn translate_expr_to_c(
    tokens: &[Token],
    locals: &BTreeMap<String, LocalInfo>,
) -> Result<String, Vec<Diagnostic>> {
    validate_expr_syntax(tokens, "Swift", locals)?;
    let mut output = String::new();
    let mut index = 0;

    while let Some(token) = tokens.get(index) {
        match &token.kind {
            TokenKind::Number(value) => {
                if *value > i32::MAX as i64 {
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
            TokenKind::Ident(value) => {
                let local = locals.get(value).expect("validated identifier");
                output.push_str(&local.c_name);
            }
            _ => {
                return Err(vec![Diagnostic::error(
                    "unsupported token in Swift expression",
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

fn validate_expr_syntax(
    tokens: &[Token],
    language: &str,
    locals: &BTreeMap<String, LocalInfo>,
) -> Result<(), Vec<Diagnostic>> {
    let mut expect_operand = true;
    let mut depth = 0usize;

    for token in tokens {
        match &token.kind {
            TokenKind::Number(value) => {
                if !expect_operand {
                    return Err(vec![Diagnostic::error(
                        format!("expected operator before value in {language} expression"),
                        Some(token.span.clone()),
                    )]);
                }
                if *value > 2_147_483_648 {
                    return Err(vec![Diagnostic::error(
                        format!(
                            "integer literal is outside the signed 32-bit range in {language} expression"
                        ),
                        Some(token.span.clone()),
                    )]);
                }
                expect_operand = false;
            }
            TokenKind::Ident(value) => {
                if !expect_operand {
                    return Err(vec![Diagnostic::error(
                        format!("expected operator before value in {language} expression"),
                        Some(token.span.clone()),
                    )]);
                }
                if !locals.contains_key(value) {
                    return Err(vec![Diagnostic::error(
                        format!("use of undeclared Swift local '{value}'"),
                        Some(token.span.clone()),
                    )]);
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
    fn accepts_let_bindings_and_identifier_expressions() {
        let output =
            compile("func main() -> Int32 {\n    let x = 40\n    let y: Int32 = 2\n    x + y\n}\n")
                .expect("compile");
        wasmparser::Validator::new()
            .validate_all(&output.wasm)
            .expect("valid wasm");
        assert!(output.metadata.wasm_bytes > 0);
    }

    #[test]
    fn accepts_var_assignments_and_return() {
        compile("func main() -> Int32 { var x: Int32 = 40; x = x + 2; return x }")
            .expect("compile");
    }

    #[test]
    fn accepts_if_else_assigning_var() {
        let output = compile(
            "func main() -> Int32 {\n    var value = 40\n    if value {\n        value = value + 2\n    } else {\n        value = 0\n    }\n    value\n}\n",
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
            "func main() -> Int32 {\n    var value = 0\n    if 1 {\n        if value + 1 {\n            value = 42\n        }\n    }\n    return value\n}\n",
        )
        .expect("compile");
    }

    #[test]
    fn preserves_interleaved_statement_order() {
        compile("func main() -> Int32 { var x = 1; x = 2; let y = x; y }").expect("compile");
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
    fn rejects_use_before_declaration() {
        let diagnostics = lint("func main() -> Int32 { let x = y + 1; x }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("undeclared"));
    }

    #[test]
    fn rejects_duplicate_local_declaration() {
        let diagnostics = lint("func main() -> Int32 { let x = 1; var x = 2; x }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("duplicate"));
    }

    #[test]
    fn rejects_assignment_to_undeclared_local() {
        let diagnostics = lint("func main() -> Int32 { x = 2; return x }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("undeclared"));
    }

    #[test]
    fn rejects_assignment_to_immutable_local() {
        let diagnostics = lint("func main() -> Int32 { let x = 1; x = 2; x }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("immutable"));
    }

    #[test]
    fn rejects_assignment_to_immutable_local_inside_if() {
        let diagnostics = lint("func main() -> Int32 { let x = 1; if x { x = 2 }; x }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("immutable"));
    }

    #[test]
    fn rejects_declarations_and_return_inside_if_blocks() {
        let diagnostics = lint("func main() -> Int32 { let x = 1; if x { let y = 2 }; x }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("declarations inside if"));

        let diagnostics = lint("func main() -> Int32 { let x = 1; if x { return x }; x }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("return inside if"));
    }

    #[test]
    fn rejects_tail_expression_if_and_comparison_condition() {
        let diagnostics = lint("func main() -> Int32 { if 1 { 2 } else { 3 } }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("expected assignment or if"));

        let diagnostics = lint("func main() -> Int32 { let x = 1; if x == 1 { }; x }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
    }

    #[test]
    fn rejects_unsupported_type_annotation() {
        let diagnostics = lint("func main() -> Int32 { let x: Int = 1; x }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("Int32"));
    }

    #[test]
    fn rejects_statement_after_return() {
        let diagnostics = lint("func main() -> Int32 { return 1; let x = 2; x }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("}"));
    }

    #[test]
    fn formats_supported_programs() {
        assert_eq!(
            format("func run()->Int32{return 5+6*7}\n"),
            "func run() -> Int32 {\n    return 5 + 6 * 7\n}\n"
        );
        assert_eq!(
            format("func main()->Int32{var x=1;x=2;let y=x;y}\n"),
            "func main() -> Int32 {\n    var x: Int32 = 1\n    x = 2\n    let y: Int32 = x\n    y\n}\n"
        );
        assert_eq!(
            format("func main()->Int32{var x=0;if x{x=x+1}else{if 1{x=42}}x}\n"),
            "func main() -> Int32 {\n    var x: Int32 = 0\n    if x {\n        x = x + 1\n    } else {\n        if 1 {\n            x = 42\n        }\n    }\n    x\n}\n"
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
