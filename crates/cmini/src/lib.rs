use language_core::{
    CompileMetadata, CompileOutput, Diagnostic, LanguageDocs, LanguageExample, LanguageFeature,
    LanguageInfo, LanguageLimitation, LanguageRuntimeContract, LimitationCategory,
    LimitationStatus, RuntimeExport, Span,
};
use std::collections::{BTreeMap, BTreeSet};
use wasm_encoder::{
    BlockType, CodeSection, ExportKind, ExportSection, Function, FunctionSection, Instruction,
    Module, TypeSection, ValType,
};

#[derive(Debug, Clone, PartialEq, Eq)]
enum TokenKind {
    Int,
    Return,
    If,
    Else,
    Ident(String),
    Number(i64),
    LParen,
    RParen,
    LBrace,
    RBrace,
    Semicolon,
    Assign,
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
struct Program {
    locals: Vec<String>,
    statements: Vec<Stmt>,
    return_expr: Expr,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Stmt {
    Decl {
        name: String,
        init: Expr,
    },
    Assign {
        name: String,
        value: Expr,
    },
    If {
        condition: Expr,
        then_branch: Vec<Stmt>,
        else_branch: Vec<Stmt>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Expr {
    Number(i32),
    Ident(String),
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
        LanguageExample {
            id: "locals".to_owned(),
            title: "Locals and assignment".to_owned(),
            description: "Uses local int declarations, assignment, comments, and identifier expressions."
                .to_owned(),
            source: "int main(void) {\n  // locals are i32 values in v3.\n  int x = 40;\n  int y = 2;\n  if (y) {\n    x = x + y;\n  }\n  return x;\n}\n"
                .to_owned(),
            stdin: String::new(),
            expected_stdout: "42".to_owned(),
        },
    ]
}

fn language_docs() -> LanguageDocs {
    LanguageDocs {
        summary: "A compact C-to-WebAssembly compiler for one-file integer programs.".to_owned(),
        description: "Compiles a deliberately small C subset directly into a WebAssembly binary. The current slice supports an int main function with local int declarations, simple assignments, if/else statements, a final return statement, comments, and signed 32-bit integer arithmetic."
            .to_owned(),
        features: vec![
            LanguageFeature {
                title: "C entry point".to_owned(),
                description: "Accepts int main() or int main(void) with a compact statement body.".to_owned(),
            },
            LanguageFeature {
                title: "Local integers".to_owned(),
                description: "Supports int local declarations with initializers, assignments to existing locals, and identifier references in expressions.".to_owned(),
            },
            LanguageFeature {
                title: "If statements".to_owned(),
                description: "Supports if (expr) { ... } with an optional else { ... } branch for assignment and nested-if statements.".to_owned(),
            },
            LanguageFeature {
                title: "Integer expressions".to_owned(),
                description: "Supports decimal i32 literals, identifiers, parentheses, unary plus/minus, and + - * / operators.".to_owned(),
            },
            LanguageFeature {
                title: "C comments".to_owned(),
                description: "Supports // line comments and /* block comments */ before compiling.".to_owned(),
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
                title: "One main function".to_owned(),
                description: "Only int main with declarations, assignments, if/else statements, and one final return expression is accepted.".to_owned(),
                full_language_behavior: "C supports declarations, control flow, multiple functions, types, initializers, and translation units.".to_owned(),
                workaround: "Keep examples to one integer main function until later C passes add loops, comparisons, block-scoped declarations, and functions.".to_owned(),
            },
            LanguageLimitation {
                category: LimitationCategory::Types,
                status: LimitationStatus::Partial,
                title: "Only signed 32-bit int".to_owned(),
                description: "All local variables and expression values are compiled as WebAssembly i32 operations.".to_owned(),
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
    let program = parse(source)?;
    let wasm = emit_wasm(&program);
    Ok(CompileOutput {
        metadata: CompileMetadata {
            wasm_bytes: wasm.len(),
            instructions: count_program_nodes(&program),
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
        Ok(program) => format_program(&program),
        Err(_) => source.trim().to_owned() + "\n",
    }
}

fn parse(source: &str) -> Result<Program, Vec<Diagnostic>> {
    let tokens = tokenize(source)?;
    let mut parser = Parser {
        tokens,
        index: 0,
        declared: BTreeSet::new(),
    };
    let program = parser.parse_program()?;
    if let Some(token) = parser.peek() {
        return Err(vec![Diagnostic::error(
            "unexpected tokens after end of main function",
            Some(token.span.clone()),
        )]);
    }
    Ok(program)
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

        let (kind, end) = match ch {
            '(' => (TokenKind::LParen, offset + ch.len_utf8()),
            ')' => (TokenKind::RParen, offset + ch.len_utf8()),
            '{' => (TokenKind::LBrace, offset + ch.len_utf8()),
            '}' => (TokenKind::RBrace, offset + ch.len_utf8()),
            ';' => (TokenKind::Semicolon, offset + ch.len_utf8()),
            '=' => (TokenKind::Assign, offset + ch.len_utf8()),
            '+' => (TokenKind::Plus, offset + ch.len_utf8()),
            '-' => (TokenKind::Minus, offset + ch.len_utf8()),
            '*' => (TokenKind::Star, offset + ch.len_utf8()),
            '/' => (TokenKind::Slash, offset + ch.len_utf8()),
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
                let value = text.parse::<i64>().map_err(|_| {
                    vec![Diagnostic::error(
                        "integer literal is outside the signed 32-bit range",
                        Some(Span { start: offset, end }),
                    )]
                })?;
                if value > 2_147_483_648 {
                    return Err(vec![Diagnostic::error(
                        "integer literal is outside the signed 32-bit range",
                        Some(Span { start: offset, end }),
                    )]);
                }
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
                let kind = match &source[offset..end] {
                    "int" => TokenKind::Int,
                    "return" => TokenKind::Return,
                    "if" => TokenKind::If,
                    "else" => TokenKind::Else,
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
            span: Span { start: offset, end },
        });
    }

    Ok(tokens)
}

struct Parser {
    tokens: Vec<Token>,
    index: usize,
    declared: BTreeSet<String>,
}

impl Parser {
    fn parse_program(&mut self) -> Result<Program, Vec<Diagnostic>> {
        self.expect(TokenKind::Int, "expected 'int' before main")?;
        self.expect_ident("main")?;
        self.expect(TokenKind::LParen, "expected '(' after main")?;
        if self.matches(&TokenKind::Int) {
            return Err(vec![Diagnostic::error(
                "main parameters are not supported yet; use main(void) or main()",
                self.previous_span(),
            )]);
        }
        if self.peek_ident("void") {
            self.index += 1;
        }
        self.expect(TokenKind::RParen, "expected ')' after main parameters")?;
        self.expect(TokenKind::LBrace, "expected '{' before function body")?;

        let mut locals = Vec::new();
        let mut statements = Vec::new();
        while !self.peek_is(&TokenKind::Return) {
            if self.peek_is(&TokenKind::RBrace) {
                return Err(vec![Diagnostic::error(
                    "expected final 'return' statement before end of main",
                    self.current_span(),
                )]);
            }
            let stmt = self.parse_statement(true)?;
            if let Stmt::Decl { name, .. } = &stmt {
                locals.push(name.clone());
            }
            statements.push(stmt);
        }

        self.expect(TokenKind::Return, "expected 'return' statement")?;
        let return_expr = self.parse_expr()?;
        self.expect(TokenKind::Semicolon, "expected ';' after return expression")?;
        self.expect(TokenKind::RBrace, "expected '}' after function body")?;

        Ok(Program {
            locals,
            statements,
            return_expr,
        })
    }

    fn parse_statement(&mut self, allow_declaration: bool) -> Result<Stmt, Vec<Diagnostic>> {
        if self.matches(&TokenKind::Int) {
            if !allow_declaration {
                return Err(vec![Diagnostic::error(
                    "declarations inside if blocks are not supported yet",
                    self.previous_span(),
                )]);
            }
            let (name, span) = self.expect_any_ident("expected local variable name")?;
            if name == "void" {
                return Err(vec![Diagnostic::error(
                    "void is not a valid local variable name",
                    Some(span),
                )]);
            }
            if !self.declared.insert(name.clone()) {
                return Err(vec![Diagnostic::error(
                    format!("local variable '{name}' is already declared"),
                    Some(span),
                )]);
            }
            self.expect(TokenKind::Assign, "expected '=' in local declaration")?;
            let init = self.parse_expr()?;
            self.expect(TokenKind::Semicolon, "expected ';' after local declaration")?;
            return Ok(Stmt::Decl { name, init });
        }

        if self.matches(&TokenKind::If) {
            return self.parse_if_statement();
        }

        let (name, span) = self.expect_any_ident("expected statement")?;
        if !self.declared.contains(&name) {
            return Err(vec![Diagnostic::error(
                format!("assignment to undeclared local variable '{name}'"),
                Some(span),
            )]);
        }
        self.expect(TokenKind::Assign, "expected '=' in assignment")?;
        let value = self.parse_expr()?;
        self.expect(TokenKind::Semicolon, "expected ';' after assignment")?;
        Ok(Stmt::Assign { name, value })
    }

    fn parse_if_statement(&mut self) -> Result<Stmt, Vec<Diagnostic>> {
        self.expect(TokenKind::LParen, "expected '(' after if")?;
        let condition = self.parse_expr()?;
        self.expect(TokenKind::RParen, "expected ')' after if condition")?;
        let then_branch = self.parse_statement_block()?;
        let else_branch = if self.matches(&TokenKind::Else) {
            self.parse_statement_block()?
        } else {
            Vec::new()
        };
        Ok(Stmt::If {
            condition,
            then_branch,
            else_branch,
        })
    }

    fn parse_statement_block(&mut self) -> Result<Vec<Stmt>, Vec<Diagnostic>> {
        self.expect(TokenKind::LBrace, "expected '{' before if body")?;
        let mut statements = Vec::new();
        while !self.peek_is(&TokenKind::RBrace) {
            if self.peek_is(&TokenKind::Return) {
                return Err(vec![Diagnostic::error(
                    "return inside if blocks is not supported yet",
                    self.current_span(),
                )]);
            }
            if self.peek().is_none() {
                return Err(vec![Diagnostic::error(
                    "expected '}' after if body",
                    self.previous_span(),
                )]);
            }
            statements.push(self.parse_statement(false)?);
        }
        self.expect(TokenKind::RBrace, "expected '}' after if body")?;
        Ok(statements)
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
            if self.consume_int32_min_operand() {
                return Ok(Expr::Number(i32::MIN));
            }
            return Ok(Expr::UnaryMinus(Box::new(self.parse_unary()?)));
        }
        if self.matches(&TokenKind::Plus) {
            return self.parse_unary();
        }
        self.parse_primary()
    }

    fn consume_int32_min_operand(&mut self) -> bool {
        match self.peek().map(|token| &token.kind) {
            Some(TokenKind::Number(2_147_483_648)) => {
                self.index += 1;
                true
            }
            Some(TokenKind::LParen) => {
                let checkpoint = self.index;
                self.index += 1;
                if self.consume_int32_min_operand() && self.matches(&TokenKind::RParen) {
                    true
                } else {
                    self.index = checkpoint;
                    false
                }
            }
            _ => false,
        }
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
                span,
            }) => {
                if value > i32::MAX as i64 {
                    return Err(vec![Diagnostic::error(
                        "integer literal is outside the signed 32-bit range",
                        Some(span),
                    )]);
                }
                Ok(Expr::Number(value as i32))
            }
            Some(Token {
                kind: TokenKind::Ident(name),
                span,
            }) => {
                if self.declared.contains(&name) {
                    Ok(Expr::Ident(name))
                } else {
                    Err(vec![Diagnostic::error(
                        format!("use of undeclared local variable '{name}'"),
                        Some(span),
                    )])
                }
            }
            Some(token) => Err(vec![Diagnostic::error(
                "expected integer literal, local variable, or parenthesized expression",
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

    fn expect_any_ident(&mut self, message: &str) -> Result<(String, Span), Vec<Diagnostic>> {
        match self.advance() {
            Some(Token {
                kind: TokenKind::Ident(value),
                span,
            }) => Ok((value, span)),
            Some(token) => Err(vec![Diagnostic::error(message, Some(token.span))]),
            None => Err(vec![Diagnostic::error(message, self.previous_span())]),
        }
    }

    fn matches(&mut self, kind: &TokenKind) -> bool {
        if self.peek_is(kind) {
            self.index += 1;
            true
        } else {
            false
        }
    }

    fn peek_is(&self, kind: &TokenKind) -> bool {
        self.peek().is_some_and(|token| token.kind == *kind)
    }

    fn peek_ident(&self, expected: &str) -> bool {
        self.peek().is_some_and(|token| match &token.kind {
            TokenKind::Ident(name) => name == expected,
            _ => false,
        })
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

fn emit_wasm(program: &Program) -> Vec<u8> {
    let local_indices: BTreeMap<_, _> = program
        .locals
        .iter()
        .enumerate()
        .map(|(index, name)| (name.as_str(), index as u32))
        .collect();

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
    let mut function = if program.locals.is_empty() {
        Function::new([])
    } else {
        Function::new([(program.locals.len() as u32, ValType::I32)])
    };
    for statement in &program.statements {
        emit_stmt(&mut function, statement, &local_indices);
    }
    emit_expr(&mut function, &program.return_expr, &local_indices);
    function.instruction(&Instruction::End);
    code.function(&function);
    module.section(&code);

    module.finish()
}

fn emit_stmt(function: &mut Function, statement: &Stmt, local_indices: &BTreeMap<&str, u32>) {
    match statement {
        Stmt::Decl { name, init } => {
            emit_expr(function, init, local_indices);
            function.instruction(&Instruction::LocalSet(local_indices[name.as_str()]));
        }
        Stmt::Assign { name, value } => {
            emit_expr(function, value, local_indices);
            function.instruction(&Instruction::LocalSet(local_indices[name.as_str()]));
        }
        Stmt::If {
            condition,
            then_branch,
            else_branch,
        } => {
            emit_expr(function, condition, local_indices);
            function.instruction(&Instruction::If(BlockType::Empty));
            for nested in then_branch {
                emit_stmt(function, nested, local_indices);
            }
            if !else_branch.is_empty() {
                function.instruction(&Instruction::Else);
                for nested in else_branch {
                    emit_stmt(function, nested, local_indices);
                }
            }
            function.instruction(&Instruction::End);
        }
    }
}

fn emit_expr(function: &mut Function, expr: &Expr, local_indices: &BTreeMap<&str, u32>) {
    match expr {
        Expr::Number(value) => {
            function.instruction(&Instruction::I32Const(*value));
        }
        Expr::Ident(name) => {
            function.instruction(&Instruction::LocalGet(local_indices[name.as_str()]));
        }
        Expr::UnaryMinus(value) => {
            function.instruction(&Instruction::I32Const(0));
            emit_expr(function, value, local_indices);
            function.instruction(&Instruction::I32Sub);
        }
        Expr::Binary { op, left, right } => {
            emit_expr(function, left, local_indices);
            emit_expr(function, right, local_indices);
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

fn count_program_nodes(program: &Program) -> usize {
    program
        .statements
        .iter()
        .map(|statement| match statement {
            Stmt::Decl { init, .. } => 1 + count_expr_nodes(init),
            Stmt::Assign { value, .. } => 1 + count_expr_nodes(value),
            Stmt::If {
                condition,
                then_branch,
                else_branch,
            } => {
                1 + count_expr_nodes(condition)
                    + then_branch.iter().map(count_stmt_nodes).sum::<usize>()
                    + else_branch.iter().map(count_stmt_nodes).sum::<usize>()
            }
        })
        .sum::<usize>()
        + count_expr_nodes(&program.return_expr)
}

fn count_stmt_nodes(statement: &Stmt) -> usize {
    match statement {
        Stmt::Decl { init, .. } => 1 + count_expr_nodes(init),
        Stmt::Assign { value, .. } => 1 + count_expr_nodes(value),
        Stmt::If {
            condition,
            then_branch,
            else_branch,
        } => {
            1 + count_expr_nodes(condition)
                + then_branch.iter().map(count_stmt_nodes).sum::<usize>()
                + else_branch.iter().map(count_stmt_nodes).sum::<usize>()
        }
    }
}

fn count_expr_nodes(expr: &Expr) -> usize {
    match expr {
        Expr::Number(_) | Expr::Ident(_) => 1,
        Expr::UnaryMinus(value) => 1 + count_expr_nodes(value),
        Expr::Binary { left, right, .. } => 1 + count_expr_nodes(left) + count_expr_nodes(right),
    }
}

fn format_program(program: &Program) -> String {
    let mut output = String::from("int main(void) {\n");
    for statement in &program.statements {
        format_stmt(&mut output, statement, 1);
    }
    output.push_str(&format!(
        "  return {};\n}}\n",
        format_expr(&program.return_expr, 0)
    ));
    output
}

fn format_stmt(output: &mut String, statement: &Stmt, indent_level: usize) {
    let indent = "  ".repeat(indent_level);
    match statement {
        Stmt::Decl { name, init } => {
            output.push_str(&format!("{indent}int {name} = {};\n", format_expr(init, 0)));
        }
        Stmt::Assign { name, value } => {
            output.push_str(&format!("{indent}{name} = {};\n", format_expr(value, 0)));
        }
        Stmt::If {
            condition,
            then_branch,
            else_branch,
        } => {
            output.push_str(&format!("{indent}if ({}) {{\n", format_expr(condition, 0)));
            for nested in then_branch {
                format_stmt(output, nested, indent_level + 1);
            }
            output.push_str(&format!("{indent}}}"));
            if else_branch.is_empty() {
                output.push('\n');
            } else {
                output.push_str(" else {\n");
                for nested in else_branch {
                    format_stmt(output, nested, indent_level + 1);
                }
                output.push_str(&format!("{indent}}}\n"));
            }
        }
    }
}

fn format_expr(expr: &Expr, parent_precedence: u8) -> String {
    match expr {
        Expr::Number(value) => value.to_string(),
        Expr::Ident(name) => name.clone(),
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
    fn accepts_locals_assignments_and_comments() {
        let output = compile(
            "int main(void) {\n  // initialize locals\n  int x = 40;\n  int y = 2;\n  /* update x */\n  x = x + y;\n  return x;\n}\n",
        )
        .expect("compile");
        wasmparser::Validator::new()
            .validate_all(&output.wasm)
            .expect("valid wasm");
        assert!(output.metadata.instructions >= 8);
    }

    #[test]
    fn accepts_if_else_and_identifier_conditions() {
        let output = compile(
            "int main(void) {\n  int x = 1;\n  int flag = 0;\n  if (flag) {\n    x = 10;\n  } else {\n    x = 42;\n  }\n  return x;\n}\n",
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
            "int main(void) {\n  int x = 1;\n  if (x) {\n    if (x - 1) {\n      x = 99;\n    }\n    x = x + 41;\n  }\n  return x;\n}\n",
        )
        .expect("compile");
    }

    #[test]
    fn accepts_int32_min_literal() {
        compile("int main(void) { return -2147483648; }").expect("compile");
        compile("int main(void) { return -((2147483648)); }").expect("compile");
    }

    #[test]
    fn rejects_positive_literal_outside_i32_range() {
        let diagnostics = lint("int main(void) { return 2147483648; }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("signed 32-bit"));
    }

    #[test]
    fn rejects_unsupported_statements() {
        let diagnostics = lint("int main(void) { while (1) { return 1; } }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
    }

    #[test]
    fn rejects_declarations_inside_if_blocks() {
        let diagnostics = lint("int main(void) { int x = 1; if (x) { int y = 2; } return x; }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("declarations inside if"));
    }

    #[test]
    fn rejects_return_inside_if_blocks() {
        let diagnostics = lint("int main(void) { int x = 1; if (x) { return 2; } return x; }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("return inside if"));
    }

    #[test]
    fn rejects_unbraced_if_body() {
        let diagnostics = lint("int main(void) { int x = 1; if (x) x = 2; return x; }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("'{'"));
    }

    #[test]
    fn rejects_stray_else() {
        let diagnostics = lint("int main(void) { int x = 1; else { x = 2; } return x; }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
    }

    #[test]
    fn rejects_use_before_declaration() {
        let diagnostics = lint("int main(void) { int x = y; return x; }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("undeclared"));
    }

    #[test]
    fn rejects_duplicate_declaration() {
        let diagnostics = lint("int main(void) { int x = 1; int x = 2; return x; }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("already declared"));
    }

    #[test]
    fn rejects_assignment_to_undeclared_local() {
        let diagnostics = lint("int main(void) { x = 1; return x; }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("undeclared"));
    }

    #[test]
    fn reports_unterminated_block_comment() {
        let diagnostics = lint("int main(void) { /* no end return 1; }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("unterminated"));
    }

    #[test]
    fn formats_supported_programs() {
        assert_eq!(
            format("int main(){int x=40;int y=2;if(y){x=x+y;}else{x=x-1;}return x;}"),
            "int main(void) {\n  int x = 40;\n  int y = 2;\n  if (y) {\n    x = x + y;\n  } else {\n    x = x - 1;\n  }\n  return x;\n}\n"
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
