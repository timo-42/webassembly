use language_core::{
    CompileOutput, Diagnostic, LanguageDocs, LanguageExample, LanguageFeature, LanguageInfo,
    LanguageLimitation, LanguageRuntimeContract, LimitationCategory, LimitationStatus,
    RuntimeExport, Span,
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
enum TokenKind {
    Program,
    Var,
    Begin,
    End,
    Halt,
    Exit,
    If,
    Then,
    Else,
    Integer,
    Div,
    Ident(String),
    Number(i32),
    LParen,
    RParen,
    Semicolon,
    Colon,
    Assign,
    Dot,
    Plus,
    Minus,
    Star,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Token {
    kind: TokenKind,
    span: Span,
    text: String,
}

pub fn language_info() -> LanguageInfo {
    LanguageInfo {
        id: "objectpascal".to_owned(),
        name: "Delphi/Object Pascal".to_owned(),
        extensions: vec!["pas".to_owned(), "pp".to_owned(), "dpr".to_owned()],
        capabilities: vec!["compile".to_owned(), "format".to_owned(), "lint".to_owned()],
        docs: language_docs(),
    }
}

pub fn examples() -> Vec<LanguageExample> {
    vec![
        LanguageExample {
            id: "return-42".to_owned(),
            title: "Return 42".to_owned(),
            description: "A minimal Object Pascal program returning a process-style exit code."
                .to_owned(),
            source: "program Answer;\nbegin\n  Halt(42);\nend.\n".to_owned(),
            stdin: String::new(),
            expected_stdout: "42".to_owned(),
        },
        LanguageExample {
            id: "variables".to_owned(),
            title: "Variables, assignment, and if".to_owned(),
            description: "Uses integer variables, assignment, comments, Pascal div, and a block if statement.".to_owned(),
            source: "program Answer;\nvar\n  x: Integer;\n  y: Integer;\nbegin\n  // variables are i32 values in v3.\n  x := 40;\n  y := 4 div 2;\n  if y then\n  begin\n    x := x + y;\n  end;\n  Halt(x);\nend.\n".to_owned(),
            stdin: String::new(),
            expected_stdout: "42".to_owned(),
        },
    ]
}

fn language_docs() -> LanguageDocs {
    LanguageDocs {
        summary: "A compact Delphi/Object Pascal-to-WebAssembly compiler for tiny integer programs."
            .to_owned(),
        description: "Compiles a deliberately small Object Pascal subset directly into a WebAssembly binary. The current slice accepts an optional program header, optional integer variable declarations, assignments, block if/else statements, and a final Halt or Exit statement with a signed 32-bit integer expression."
            .to_owned(),
        features: vec![
            LanguageFeature {
                title: "Program block".to_owned(),
                description: "Accepts optional program Name; followed by optional var declarations and begin ... end.".to_owned(),
            },
            LanguageFeature {
                title: "Integer variables".to_owned(),
                description: "Supports var declarations like x: Integer; plus x := expr; assignments before the final exit statement.".to_owned(),
            },
            LanguageFeature {
                title: "Block if statements".to_owned(),
                description: "Supports if expr then begin ... end with an optional else begin ... end branch.".to_owned(),
            },
            LanguageFeature {
                title: "Exit-code statement".to_owned(),
                description: "Supports Halt(expr) and Exit(expr) as the final statement in the program body.".to_owned(),
            },
            LanguageFeature {
                title: "Integer expressions".to_owned(),
                description: "Supports decimal i32 literals, variables, parentheses, unary plus/minus, + - *, and Pascal div.".to_owned(),
            },
        ],
        limitations: vec![
            LanguageLimitation {
                category: LimitationCategory::Syntax,
                status: LimitationStatus::Partial,
                title: "One program body".to_owned(),
                description: "The program body supports assignments, block if/else statements, and one final Halt(expr) or Exit(expr) statement.".to_owned(),
                full_language_behavior: "Delphi/Object Pascal supports declarations, units, uses clauses, variables, routines, classes, properties, exceptions, generics, and many statement forms.".to_owned(),
                workaround: "Keep examples to integer variables, assignments, block conditionals, and one final exit until later Object Pascal passes add broader statements and routines.".to_owned(),
            },
            LanguageLimitation {
                category: LimitationCategory::Types,
                status: LimitationStatus::Partial,
                title: "Only signed 32-bit integer expressions".to_owned(),
                description: "All variables and expression values are compiled as WebAssembly i32 operations. The / operator is rejected because Pascal uses it for real division.".to_owned(),
                full_language_behavior: "Object Pascal has integer, real, string, set, array, record, class, pointer, procedural, and generic types with dialect-specific details.".to_owned(),
                workaround: "Use div for integer division and keep values within signed 32-bit arithmetic.".to_owned(),
            },
            LanguageLimitation {
                category: LimitationCategory::StandardLibrary,
                status: LimitationStatus::Unsupported,
                title: "No RTL or units".to_owned(),
                description: "uses clauses, typed constants, WriteLn, SysUtils, Delphi RTL behavior, and Free Pascal compatibility modes are not implemented yet.".to_owned(),
                full_language_behavior: "Real Delphi/Object Pascal programs rely on compiler modes, units, initialization/finalization, and runtime libraries.".to_owned(),
                workaround: "Use pure Halt or Exit examples for now.".to_owned(),
            },
        ],
        examples: examples(),
        runtime: LanguageRuntimeContract {
            description: "Generated modules export a run function that evaluates the program body and returns its i32 result.".to_owned(),
            exports: vec![RuntimeExport {
                name: "run".to_owned(),
                signature: "() -> i32".to_owned(),
                description: "Runs the program and returns its Halt or Exit integer value.".to_owned(),
            }],
            input: "No stdin is read in the current Object Pascal subset.".to_owned(),
            output: "The JavaScript adapter reports run() as an exitCode number.".to_owned(),
        },
    }
}

pub fn compile(source: &str) -> Result<CompileOutput, Vec<Diagnostic>> {
    let parsed = parse(source)?;
    let mut c_source = String::from("int main(void) {");
    for declaration in &parsed.declarations {
        c_source.push_str(&format!(" int {} = 0;", declaration.c_name));
    }
    for statement in &parsed.statements {
        emit_stmt_to_c(statement, &mut c_source);
    }
    c_source.push_str(&format!(" return {}; }}", parsed.result.c_expr));
    cmini::compile(&c_source)
}

fn emit_stmt_to_c(statement: &Stmt, output: &mut String) {
    match statement {
        Stmt::Assign(assignment) => {
            output.push_str(&format!(" {} = {};", assignment.c_name, assignment.c_expr));
        }
        Stmt::If {
            condition_c,
            then_branch,
            else_branch,
            ..
        } => {
            output.push_str(&format!(" if ({condition_c}) {{"));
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
            let header = parsed
                .program_name
                .map(|name| format!("program {name};\n"))
                .unwrap_or_default();
            let declarations = if parsed.declarations.is_empty() {
                String::new()
            } else {
                let mut output = String::from("var\n");
                for declaration in &parsed.declarations {
                    output.push_str(&format!("  {}: Integer;\n", declaration.pascal_name));
                }
                output
            };
            let mut statements = String::new();
            for statement in &parsed.statements {
                format_stmt(statement, 1, &mut statements);
            }
            let exit_name = match parsed.result.kind {
                ExitKind::Halt => "Halt",
                ExitKind::Exit => "Exit",
            };
            format!(
                "{header}{declarations}begin\n{statements}  {exit_name}({});\nend.\n",
                parsed.result.pascal_expr
            )
        }
        Err(_) => source.trim().to_owned() + "\n",
    }
}

fn format_stmt(statement: &Stmt, depth: usize, output: &mut String) {
    let indent = "  ".repeat(depth);
    match statement {
        Stmt::Assign(assignment) => {
            output.push_str(&format!(
                "{indent}{} := {};\n",
                assignment.pascal_name, assignment.pascal_expr
            ));
        }
        Stmt::If {
            condition_pascal,
            then_branch,
            else_branch,
            ..
        } => {
            output.push_str(&format!("{indent}if {condition_pascal} then\n"));
            output.push_str(&format!("{indent}begin\n"));
            for statement in then_branch {
                format_stmt(statement, depth + 1, output);
            }
            output.push_str(&format!("{indent}end"));
            if else_branch.is_empty() {
                output.push_str(";\n");
            } else {
                output.push('\n');
                output.push_str(&format!("{indent}else\n"));
                output.push_str(&format!("{indent}begin\n"));
                for statement in else_branch {
                    format_stmt(statement, depth + 1, output);
                }
                output.push_str(&format!("{indent}end;\n"));
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedProgram {
    program_name: Option<String>,
    declarations: Vec<VarDecl>,
    statements: Vec<Stmt>,
    result: ExitStmt,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct VarDecl {
    pascal_name: String,
    canonical_name: String,
    c_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct AssignStmt {
    pascal_name: String,
    c_name: String,
    pascal_expr: String,
    c_expr: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Stmt {
    Assign(AssignStmt),
    If {
        condition_pascal: String,
        condition_c: String,
        then_branch: Vec<Stmt>,
        else_branch: Vec<Stmt>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ExitStmt {
    kind: ExitKind,
    pascal_expr: String,
    c_expr: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExitKind {
    Halt,
    Exit,
}

fn parse(source: &str) -> Result<ParsedProgram, Vec<Diagnostic>> {
    let tokens = tokenize(source)?;
    let mut parser = Parser {
        tokens,
        index: 0,
        variables: BTreeMap::new(),
        declared: BTreeSet::new(),
    };
    let parsed = parser.parse_program()?;
    if let Some(token) = parser.peek() {
        return Err(vec![Diagnostic::error(
            "unexpected tokens after final end.",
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
            '{' => {
                let mut closed = false;
                for (_, comment_ch) in chars.by_ref() {
                    if comment_ch == '}' {
                        closed = true;
                        break;
                    }
                }
                if !closed {
                    return Err(vec![Diagnostic::error(
                        "unterminated brace comment",
                        Some(Span::point(offset)),
                    )]);
                }
                continue;
            }
            '(' if chars.peek().is_some_and(|(_, next)| *next == '*') => {
                chars.next();
                let mut closed = false;
                let mut previous_star = false;
                for (_, comment_ch) in chars.by_ref() {
                    if previous_star && comment_ch == ')' {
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
            '/' if chars.peek().is_some_and(|(_, next)| *next == '/') => {
                chars.next();
                for (_, comment_ch) in chars.by_ref() {
                    if comment_ch == '\n' {
                        break;
                    }
                }
                continue;
            }
            '/' => {
                return Err(vec![Diagnostic::error(
                    "Pascal / performs real division; use div for integer division",
                    Some(Span::point(offset)),
                )]);
            }
            _ => {}
        }

        let start = offset;
        let kind = match ch {
            '(' => TokenKind::LParen,
            ')' => TokenKind::RParen,
            ';' => TokenKind::Semicolon,
            ':' if chars.peek().is_some_and(|(_, next)| *next == '=') => {
                chars.next();
                tokens.push(Token {
                    kind: TokenKind::Assign,
                    span: Span {
                        start,
                        end: start + 2,
                    },
                    text: ":=".to_owned(),
                });
                continue;
            }
            ':' => TokenKind::Colon,
            '.' => TokenKind::Dot,
            '+' => TokenKind::Plus,
            '-' => TokenKind::Minus,
            '*' => TokenKind::Star,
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
                let lower = text.to_ascii_lowercase();
                let kind = match lower.as_str() {
                    "program" => TokenKind::Program,
                    "var" => TokenKind::Var,
                    "begin" => TokenKind::Begin,
                    "end" => TokenKind::End,
                    "halt" => TokenKind::Halt,
                    "exit" => TokenKind::Exit,
                    "if" => TokenKind::If,
                    "then" => TokenKind::Then,
                    "else" => TokenKind::Else,
                    "integer" => TokenKind::Integer,
                    "div" => TokenKind::Div,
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
    variables: BTreeMap<String, VarDecl>,
    declared: BTreeSet<String>,
}

impl Parser {
    fn parse_program(&mut self) -> Result<ParsedProgram, Vec<Diagnostic>> {
        let program_name = if self.matches(&TokenKind::Program) {
            let name = self.expect_identifier("expected program name after program")?;
            self.expect(TokenKind::Semicolon, "expected ';' after program name")?;
            Some(name)
        } else {
            None
        };

        let declarations = if self.matches(&TokenKind::Var) {
            self.parse_var_declarations()?
        } else {
            Vec::new()
        };

        self.expect(TokenKind::Begin, "expected begin before program body")?;
        let mut statements = Vec::new();
        while !self.peek_is_halt_like() {
            if self
                .peek()
                .is_some_and(|token| token.kind == TokenKind::End)
            {
                return Err(vec![Diagnostic::error(
                    "expected final Halt(expr) or Exit(expr) before end",
                    self.current_span(),
                )]);
            }
            statements.push(self.parse_statement()?);
        }
        let result = self.parse_exit_statement()?;
        self.expect(TokenKind::End, "expected end after program body")?;
        self.expect(TokenKind::Dot, "expected '.' after final end")?;

        Ok(ParsedProgram {
            program_name,
            declarations,
            statements,
            result,
        })
    }

    fn parse_var_declarations(&mut self) -> Result<Vec<VarDecl>, Vec<Diagnostic>> {
        let mut declarations = Vec::new();
        while !self
            .peek()
            .is_some_and(|token| token.kind == TokenKind::Begin)
        {
            let (pascal_name, span) =
                self.expect_identifier_with_span("expected variable name in var section")?;
            let canonical_name = canonical_identifier(&pascal_name);
            if !self.declared.insert(canonical_name.clone()) {
                return Err(vec![Diagnostic::error(
                    format!("variable '{pascal_name}' is already declared"),
                    Some(span),
                )]);
            }
            self.expect(TokenKind::Colon, "expected ':' after variable name")?;
            self.expect(
                TokenKind::Integer,
                "expected Integer type in var declaration",
            )?;
            self.expect(TokenKind::Semicolon, "expected ';' after var declaration")?;
            let declaration = VarDecl {
                pascal_name,
                canonical_name: canonical_name.clone(),
                c_name: format!("p{}", declarations.len()),
            };
            self.variables.insert(canonical_name, declaration.clone());
            declarations.push(declaration);
        }
        Ok(declarations)
    }

    fn parse_statement(&mut self) -> Result<Stmt, Vec<Diagnostic>> {
        if self.peek().is_some_and(|token| token.kind == TokenKind::If) {
            return self.parse_if_statement();
        }
        self.parse_assignment().map(Stmt::Assign)
    }

    fn parse_if_statement(&mut self) -> Result<Stmt, Vec<Diagnostic>> {
        self.expect(TokenKind::If, "expected if")?;
        let condition_tokens = self.collect_expr_until_then()?;
        self.expect(TokenKind::Then, "expected then after if condition")?;
        let then_branch = self.parse_statement_block("then")?;

        let had_semicolon = self.matches(&TokenKind::Semicolon);
        if had_semicolon
            && self
                .peek()
                .is_some_and(|token| token.kind == TokenKind::Else)
        {
            return Err(vec![Diagnostic::error(
                "do not put ';' before else in Object Pascal if statements",
                self.current_span(),
            )]);
        }

        let else_branch = if self.matches(&TokenKind::Else) {
            let branch = self.parse_statement_block("else")?;
            self.matches(&TokenKind::Semicolon);
            branch
        } else {
            Vec::new()
        };

        Ok(Stmt::If {
            condition_pascal: format_pascal_expr(&condition_tokens),
            condition_c: translate_expr_to_c(&condition_tokens, &self.variables)?,
            then_branch,
            else_branch,
        })
    }

    fn parse_statement_block(&mut self, label: &str) -> Result<Vec<Stmt>, Vec<Diagnostic>> {
        self.expect(TokenKind::Begin, &format!("expected begin after {label}"))?;
        let mut statements = Vec::new();
        while !self
            .peek()
            .is_some_and(|token| token.kind == TokenKind::End)
        {
            if self.peek_is_halt_like() {
                return Err(vec![Diagnostic::error(
                    "Halt or Exit inside if blocks is not supported yet",
                    self.current_span(),
                )]);
            }
            if self.peek().is_none() {
                return Err(vec![Diagnostic::error(
                    "expected end after if block",
                    self.previous_span(),
                )]);
            }
            statements.push(self.parse_statement()?);
        }
        self.expect(TokenKind::End, "expected end after if block")?;
        Ok(statements)
    }

    fn parse_assignment(&mut self) -> Result<AssignStmt, Vec<Diagnostic>> {
        let (pascal_name, span) =
            self.expect_identifier_with_span("expected assignment statement")?;
        let canonical_name = canonical_identifier(&pascal_name);
        let Some(declaration) = self.variables.get(&canonical_name).cloned() else {
            return Err(vec![Diagnostic::error(
                format!("assignment to undeclared variable '{pascal_name}'"),
                Some(span),
            )]);
        };
        self.expect(TokenKind::Assign, "expected ':=' in assignment")?;
        let expr_tokens = self.collect_expr_until_semicolon()?;
        self.expect(TokenKind::Semicolon, "expected ';' after assignment")?;
        let pascal_expr = format_pascal_expr(&expr_tokens);
        let c_expr = translate_expr_to_c(&expr_tokens, &self.variables)?;
        Ok(AssignStmt {
            pascal_name: declaration.pascal_name,
            c_name: declaration.c_name,
            pascal_expr,
            c_expr,
        })
    }

    fn parse_exit_statement(&mut self) -> Result<ExitStmt, Vec<Diagnostic>> {
        let kind = self.expect_halt_like()?;
        self.expect(TokenKind::LParen, "expected '(' after Halt or Exit")?;
        let expr_tokens = self.collect_expr_tokens()?;
        self.expect(
            TokenKind::RParen,
            "expected ')' after Halt or Exit expression",
        )?;
        self.matches(&TokenKind::Semicolon);

        let pascal_expr = format_pascal_expr(&expr_tokens);
        let c_expr = translate_expr_to_c(&expr_tokens, &self.variables)?;

        Ok(ExitStmt {
            kind,
            pascal_expr,
            c_expr,
        })
    }

    fn collect_expr_until_semicolon(&mut self) -> Result<Vec<Token>, Vec<Diagnostic>> {
        let mut depth = 0usize;
        let mut expr_tokens = Vec::new();

        while let Some(token) = self.peek() {
            match token.kind {
                TokenKind::Semicolon if depth == 0 => break,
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
                "expected expression in assignment",
                self.current_span(),
            )]);
        }

        Ok(expr_tokens)
    }

    fn collect_expr_until_then(&mut self) -> Result<Vec<Token>, Vec<Diagnostic>> {
        let mut depth = 0usize;
        let mut expr_tokens = Vec::new();

        while let Some(token) = self.peek() {
            match token.kind {
                TokenKind::Then if depth == 0 => break,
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

    fn collect_expr_tokens(&mut self) -> Result<Vec<Token>, Vec<Diagnostic>> {
        let mut depth = 0usize;
        let mut expr_tokens = Vec::new();

        while let Some(token) = self.peek() {
            match token.kind {
                TokenKind::RParen if depth == 0 => break,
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
                "expected expression inside Halt or Exit",
                self.current_span(),
            )]);
        }

        Ok(expr_tokens)
    }

    fn expect_halt_like(&mut self) -> Result<ExitKind, Vec<Diagnostic>> {
        if self.matches(&TokenKind::Halt) {
            return Ok(ExitKind::Halt);
        }
        if self.matches(&TokenKind::Exit) {
            return Ok(ExitKind::Exit);
        }
        Err(vec![Diagnostic::error(
            "expected Halt(expr) or Exit(expr) statement",
            self.current_span(),
        )])
    }

    fn peek_is_halt_like(&self) -> bool {
        self.peek()
            .is_some_and(|token| token.kind == TokenKind::Halt || token.kind == TokenKind::Exit)
    }

    fn expect_identifier(&mut self, message: &str) -> Result<String, Vec<Diagnostic>> {
        self.expect_identifier_with_span(message)
            .map(|(value, _)| value)
    }

    fn expect_identifier_with_span(
        &mut self,
        message: &str,
    ) -> Result<(String, Span), Vec<Diagnostic>> {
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

fn format_pascal_expr(tokens: &[Token]) -> String {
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
            TokenKind::Plus | TokenKind::Minus | TokenKind::Star | TokenKind::Div => {
                if !output.ends_with(' ') && !output.ends_with('(') {
                    output.push(' ');
                }
                output.push_str(match token.kind {
                    TokenKind::Plus => "+",
                    TokenKind::Minus => "-",
                    TokenKind::Star => "*",
                    TokenKind::Div => "div",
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
    variables: &BTreeMap<String, VarDecl>,
) -> Result<String, Vec<Diagnostic>> {
    validate_expr_syntax(tokens, "Object Pascal", variables)?;
    let mut output = String::new();

    for token in tokens {
        match &token.kind {
            TokenKind::Number(_) => output.push_str(&token.text),
            TokenKind::LParen => output.push('('),
            TokenKind::RParen => output.push(')'),
            TokenKind::Plus => output.push('+'),
            TokenKind::Minus => output.push('-'),
            TokenKind::Star => output.push('*'),
            TokenKind::Div => output.push('/'),
            TokenKind::Ident(name) => {
                let canonical_name = canonical_identifier(name);
                let Some(declaration) = variables.get(&canonical_name) else {
                    return Err(vec![Diagnostic::error(
                        format!("use of undeclared variable '{name}'"),
                        Some(token.span.clone()),
                    )]);
                };
                output.push_str(&declaration.c_name);
            }
            _ => {
                return Err(vec![Diagnostic::error(
                    "unsupported token in Object Pascal expression",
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
    variables: &BTreeMap<String, VarDecl>,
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
                if let TokenKind::Ident(name) = &token.kind {
                    let canonical_name = canonical_identifier(name);
                    if !variables.contains_key(&canonical_name) {
                        return Err(vec![Diagnostic::error(
                            format!("use of undeclared variable '{name}'"),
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
            TokenKind::Plus | TokenKind::Minus | TokenKind::Star | TokenKind::Div => {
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

fn canonical_identifier(value: &str) -> String {
    value.to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;
    use language_core::Severity;

    #[test]
    fn compiles_minimal_program_to_valid_wasm() {
        let output = compile("program Answer; begin Halt(42); end.").expect("compile");
        wasmparser::Validator::new()
            .validate_all(&output.wasm)
            .expect("valid wasm");
        assert!(output.metadata.wasm_bytes > 0);
    }

    #[test]
    fn accepts_headerless_program_and_integer_division() {
        compile("begin Exit(6 * (7 + 1) div 2); end.").expect("compile");
    }

    #[test]
    fn accepts_comments_and_case_insensitive_keywords() {
        compile("PROGRAM Answer; {ok} BEGIN // line\n HaLt((*gap*)42); END.").expect("compile");
    }

    #[test]
    fn accepts_variables_assignments_and_identifier_expressions() {
        let output = compile(
            "program Answer;\nvar\n  x: Integer;\n  y: Integer;\nbegin\n  x := 40;\n  y := 2;\n  x := x + y;\n  Exit(x);\nend.\n",
        )
        .expect("compile");
        wasmparser::Validator::new()
            .validate_all(&output.wasm)
            .expect("valid wasm");
        assert!(output.metadata.instructions >= 8);
    }

    #[test]
    fn accepts_if_then_else_blocks() {
        let output = compile(
            "program Answer;\nvar\n  x: Integer;\nbegin\n  x := 0;\n  if 1 then\n  begin\n    x := 42;\n  end\n  else\n  begin\n    x := 0;\n  end;\n  Halt(x);\nend.\n",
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
            "var\n  x: Integer;\nbegin\n  x := 0;\n  if 1 then\n  begin\n    if x + 1 then\n    begin\n      x := 42;\n    end;\n  end;\n  Exit(x);\nend.\n",
        )
        .expect("compile");
    }

    #[test]
    fn accepts_case_insensitive_identifiers() {
        compile("var\n  X: Integer;\nbegin\n  x := 40;\n  Halt(X + 2);\nend.").expect("compile");
    }

    #[test]
    fn rejects_duplicate_variable_declaration() {
        let diagnostics = lint("var\n  X: Integer;\n  x: Integer;\nbegin\n  Halt(0);\nend.");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("already declared"));
    }

    #[test]
    fn rejects_assignment_to_undeclared_variable() {
        let diagnostics = lint("begin\n  x := 1;\n  Halt(x);\nend.");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("undeclared"));
    }

    #[test]
    fn rejects_undeclared_identifier_in_exit_expression() {
        let diagnostics = lint("begin\n  Halt(x);\nend.");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("undeclared"));
    }

    #[test]
    fn rejects_statement_after_exit() {
        let diagnostics = lint("var\n  x: Integer;\nbegin\n  Halt(1);\n  x := 2;\nend.");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("expected end"));
    }

    #[test]
    fn rejects_unblocked_if_body() {
        let diagnostics = lint("var\n  x: Integer;\nbegin\n  if 1 then x := 2;\n  Halt(x);\nend.");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("begin"));
    }

    #[test]
    fn rejects_semicolon_before_else() {
        let diagnostics = lint(
            "var\n  x: Integer;\nbegin\n  if 1 then\n  begin\n    x := 2;\n  end;\n  else\n  begin\n    x := 3;\n  end;\n  Halt(x);\nend.",
        );
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("before else"));
    }

    #[test]
    fn rejects_exit_inside_if_block() {
        let diagnostics =
            lint("begin\n  if 1 then\n  begin\n    Halt(1);\n  end;\n  Halt(2);\nend.");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("inside if"));
    }

    #[test]
    fn rejects_var_inside_if_block() {
        let diagnostics = lint(
            "begin\n  if 1 then\n  begin\n    var\n      x: Integer;\n  end;\n  Halt(2);\nend.",
        );
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
    }

    #[test]
    fn rejects_stray_else() {
        let diagnostics = lint("begin\n  else\n  begin\n  end;\n  Halt(1);\nend.");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
    }

    #[test]
    fn rejects_real_division_operator() {
        let diagnostics = lint("begin Halt(8 / 2); end.");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("real division"));
    }

    #[test]
    fn rejects_malformed_expression() {
        let diagnostics = lint("begin Halt(1 2); end.");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("operator"));
    }

    #[test]
    fn formats_supported_programs() {
        assert_eq!(
            format("program answer;var x:integer;begin x:=40;if x then begin x:=x+2;end else begin x:=1;end;halt(x);end."),
            "program answer;\nvar\n  x: Integer;\nbegin\n  x := 40;\n  if x then\n  begin\n    x := x + 2;\n  end\n  else\n  begin\n    x := 1;\n  end;\n  Halt(x);\nend.\n"
        );
    }

    #[test]
    fn language_info_examples_compile() {
        let info = language_info();
        assert_eq!(info.id, "objectpascal");
        assert!(!info.docs.examples.is_empty());
        serde_json::to_string(&info).expect("language info serializes");

        for example in examples() {
            compile(&example.source).expect("example compiles");
        }
    }
}
