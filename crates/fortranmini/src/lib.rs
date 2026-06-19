use std::collections::BTreeMap;

use language_core::{
    CompileOutput, Diagnostic, LanguageDocs, LanguageExample, LanguageFeature, LanguageInfo,
    LanguageLimitation, LanguageRuntimeContract, LimitationCategory, LimitationStatus,
    RuntimeExport, Span,
};

#[derive(Debug, Clone, PartialEq, Eq)]
enum TokenKind {
    Program,
    Implicit,
    None,
    Integer,
    Stop,
    End,
    Ident(String),
    Number(i64),
    LParen,
    RParen,
    Plus,
    Minus,
    Star,
    Slash,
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
        id: "fortran".to_owned(),
        name: "Fortran".to_owned(),
        extensions: vec!["f90".to_owned(), "f95".to_owned(), "f03".to_owned()],
        capabilities: vec!["compile".to_owned(), "format".to_owned(), "lint".to_owned()],
        docs: language_docs(),
    }
}

pub fn examples() -> Vec<LanguageExample> {
    vec![
        LanguageExample {
            id: "stop-42".to_owned(),
            title: "Stop 42".to_owned(),
            description: "A minimal free-form Fortran main program returning a stop code."
                .to_owned(),
            source: "program main\n  stop 42\nend program main\n".to_owned(),
            stdin: String::new(),
            expected_stdout: "42".to_owned(),
        },
        LanguageExample {
            id: "comments-precedence".to_owned(),
            title: "Comments and precedence".to_owned(),
            description: "Uses a Fortran line comment, unary minus, and integer arithmetic."
                .to_owned(),
            source: "program main\n  ! unary minus and parentheses are accepted\n  stop -(5 + 6) * 7 / 11\nend program main\n"
                .to_owned(),
            stdin: String::new(),
            expected_stdout: "-7".to_owned(),
        },
        LanguageExample {
            id: "locals-and-assignment".to_owned(),
            title: "Locals and assignment".to_owned(),
            description: "Uses Fortran comments, initialized Integer locals, assignment, and a stop code."
                .to_owned(),
            source: "program main\n  implicit none\n  integer :: value = 40\n  ! Fortran v2 supports straight-line Integer locals.\n  value = value + 2\n  stop value\nend program main\n"
                .to_owned(),
            stdin: String::new(),
            expected_stdout: "42".to_owned(),
        },
    ]
}

fn language_docs() -> LanguageDocs {
    LanguageDocs {
        summary: "A compact Fortran-to-WebAssembly compiler for one main program."
            .to_owned(),
        description: "Parses a deliberately small free-form Fortran subset and lowers it through the shared C-subset backend to produce a WebAssembly binary. The current slice accepts one program main with initialized Integer locals, assignment statements, identifier expressions, and a final stop expression."
            .to_owned(),
        features: vec![
            LanguageFeature {
                title: "Main program stop code".to_owned(),
                description: "Accepts one program main body ending in a single stop expression.".to_owned(),
            },
            LanguageFeature {
                title: "Integer expressions".to_owned(),
                description: "Supports decimal i32 literals, local identifiers, parentheses, unary plus/minus, and + - * / operators.".to_owned(),
            },
            LanguageFeature {
                title: "Straight-line locals".to_owned(),
                description: "Supports optional implicit none, initialized Integer declarations, and assignment statements before the final stop.".to_owned(),
            },
            LanguageFeature {
                title: "Fortran line comments".to_owned(),
                description: "Supports free-form Fortran ! line comments before compiling.".to_owned(),
            },
        ],
        limitations: vec![
            LanguageLimitation {
                category: LimitationCategory::Syntax,
                status: LimitationStatus::Partial,
                title: "One main program".to_owned(),
                description: "Only program main with optional implicit none, straight-line declarations, assignments, and one final stop expression is accepted.".to_owned(),
                full_language_behavior: "Fortran supports program units, modules, submodules, procedures, declarations, blocks, loops, conditionals, array syntax, interfaces, derived types, coarrays, and more.".to_owned(),
                workaround: "Keep examples to one stop-code program with simple scalar Integer locals until later Fortran passes add richer statements.".to_owned(),
            },
            LanguageLimitation {
                category: LimitationCategory::Types,
                status: LimitationStatus::Partial,
                title: "Only default Integer-shaped i32 values".to_owned(),
                description: "All local and expression values are compiled as WebAssembly i32 operations.".to_owned(),
                full_language_behavior: "Fortran has kind-parametrized numeric types, arrays, implicit and explicit typing, intrinsic procedures, operator overloads, and runtime checks.".to_owned(),
                workaround: "Use small integer examples that fit signed 32-bit arithmetic.".to_owned(),
            },
            LanguageLimitation {
                category: LimitationCategory::Tooling,
                status: LimitationStatus::Unsupported,
                title: "No modules, intrinsics, IO, or runtime".to_owned(),
                description: "The compiler does not implement Fortran modules, print/read, intrinsic procedures, or compiler/runtime services yet.".to_owned(),
                full_language_behavior: "Practical Fortran compilation normally includes multiple program units, module files, declarations, array descriptors, intrinsics, IO libraries, and target runtime support.".to_owned(),
                workaround: "Use pure stop-code examples with simple scalar Integer locals for now.".to_owned(),
            },
        ],
        examples: examples(),
        runtime: LanguageRuntimeContract {
            description: "Generated modules export a run function that evaluates the source stop expression and returns its i32 value.".to_owned(),
            exports: vec![RuntimeExport {
                name: "run".to_owned(),
                signature: "() -> i32".to_owned(),
                description: "Runs the compiled Fortran subset program and returns its stop code as an i32 value.".to_owned(),
            }],
            input: "No stdin is read in the current Fortran subset.".to_owned(),
            output: "The JavaScript adapter reports run() as an exitCode number.".to_owned(),
        },
    }
}

pub fn compile(source: &str) -> Result<CompileOutput, Vec<Diagnostic>> {
    let parsed = parse(source)?;
    let mut c_source = "int main(void) {".to_owned();
    for declaration in &parsed.declarations {
        c_source.push_str(" int ");
        c_source.push_str(&declaration.c_name);
        c_source.push_str(" = ");
        c_source.push_str(&declaration.c_expr);
        c_source.push(';');
    }
    for assignment in &parsed.assignments {
        c_source.push(' ');
        c_source.push_str(&assignment.c_name);
        c_source.push_str(" = ");
        c_source.push_str(&assignment.c_expr);
        c_source.push(';');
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
            let mut output = format!("program {}\n", parsed.program_name);
            if parsed.has_implicit_none {
                output.push_str("  implicit none\n");
            }
            for declaration in &parsed.declarations {
                output.push_str("  integer :: ");
                output.push_str(&declaration.fortran_name);
                output.push_str(" = ");
                output.push_str(&declaration.fortran_expr);
                output.push('\n');
            }
            for assignment in &parsed.assignments {
                output.push_str("  ");
                output.push_str(&assignment.fortran_name);
                output.push_str(" = ");
                output.push_str(&assignment.fortran_expr);
                output.push('\n');
            }
            output.push_str("  stop ");
            output.push_str(&parsed.result.fortran_expr);
            output.push_str("\nend program ");
            output.push_str(&parsed.program_name);
            output.push('\n');
            output
        }
        Err(_) => source.trim().to_owned() + "\n",
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedProgram {
    program_name: String,
    has_implicit_none: bool,
    declarations: Vec<DeclStmt>,
    assignments: Vec<AssignStmt>,
    result: StopStmt,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct DeclStmt {
    fortran_name: String,
    c_name: String,
    fortran_expr: String,
    c_expr: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct AssignStmt {
    fortran_name: String,
    c_name: String,
    fortran_expr: String,
    c_expr: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct StopStmt {
    fortran_expr: String,
    c_expr: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct LocalInfo {
    c_name: String,
}

fn parse(source: &str) -> Result<ParsedProgram, Vec<Diagnostic>> {
    let tokens = tokenize(source)?;
    let mut parser = Parser {
        tokens,
        index: 0,
        locals: BTreeMap::new(),
    };
    let parsed = parser.parse_file()?;
    if let Some(token) = parser.peek() {
        return Err(vec![Diagnostic::error(
            "unexpected tokens after Fortran program",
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

        if ch == '!' {
            for (_, comment_ch) in chars.by_ref() {
                if comment_ch == '\n' {
                    break;
                }
            }
            continue;
        }

        let start = offset;
        let kind = match ch {
            '(' => TokenKind::LParen,
            ')' => TokenKind::RParen,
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
                let lower = text.to_ascii_lowercase();
                let kind = match lower.as_str() {
                    "program" => TokenKind::Program,
                    "implicit" => TokenKind::Implicit,
                    "none" => TokenKind::None,
                    "integer" => TokenKind::Integer,
                    "stop" => TokenKind::Stop,
                    "end" => TokenKind::End,
                    _ => TokenKind::Ident(text.to_owned()),
                };
                tokens.push(Token {
                    kind,
                    span: Span { start, end },
                    text: text.to_owned(),
                });
                continue;
            }
            ':' => TokenKind::Colon,
            '=' => TokenKind::Equals,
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
    fn parse_file(&mut self) -> Result<ParsedProgram, Vec<Diagnostic>> {
        self.expect(TokenKind::Program, "expected program declaration")?;
        let program_name = self.expect_main_ident()?;
        let has_implicit_none = self.parse_optional_implicit_none()?;
        let mut declarations = Vec::new();
        while self.peek_kind_is(&TokenKind::Integer) {
            declarations.push(self.parse_declaration()?);
        }
        let mut assignments = Vec::new();
        while self.peek_assignment_start() {
            assignments.push(self.parse_assignment()?);
        }
        self.expect(TokenKind::Stop, "expected stop statement")?;
        let expr_tokens = self.collect_expr_tokens_until_stop_end()?;
        self.expect(TokenKind::End, "expected end after stop statement")?;
        if self.matches(&TokenKind::Program) {
            if let Some(end_name) = self.optional_ident()? {
                if !end_name.eq_ignore_ascii_case(&program_name) {
                    return Err(vec![Diagnostic::error(
                        "end program name does not match program declaration",
                        self.previous_span(),
                    )]);
                }
            }
        } else if let Some(token) = self.peek() {
            if matches!(token.kind, TokenKind::Ident(_)) {
                return Err(vec![Diagnostic::error(
                    "expected program before end program name",
                    Some(token.span.clone()),
                )]);
            }
        }

        Ok(ParsedProgram {
            program_name,
            has_implicit_none,
            declarations,
            assignments,
            result: StopStmt {
                fortran_expr: format_fortran_expr(&expr_tokens, &self.locals),
                c_expr: translate_expr_to_c(&expr_tokens, &self.locals)?,
            },
        })
    }

    fn parse_declaration(&mut self) -> Result<DeclStmt, Vec<Diagnostic>> {
        self.expect(TokenKind::Integer, "expected Integer declaration")?;
        self.expect(TokenKind::Colon, "expected '::' in Integer declaration")?;
        self.expect(TokenKind::Colon, "expected '::' in Integer declaration")?;
        let (fortran_name, canonical_name, name_span) =
            self.expect_local_ident("expected local name")?;
        if self.locals.contains_key(&canonical_name) {
            return Err(vec![Diagnostic::error(
                format!("duplicate Fortran local '{fortran_name}'"),
                Some(name_span),
            )]);
        }
        self.expect(TokenKind::Equals, "expected '=' in Integer declaration")?;
        let expr_tokens = self.collect_expr_tokens_until_statement_boundary()?;

        let c_name = format!("f{}", self.locals.len());
        let declaration = DeclStmt {
            fortran_name,
            c_name: c_name.clone(),
            fortran_expr: format_fortran_expr(&expr_tokens, &self.locals),
            c_expr: translate_expr_to_c(&expr_tokens, &self.locals)?,
        };
        self.locals.insert(canonical_name, LocalInfo { c_name });
        Ok(declaration)
    }

    fn parse_assignment(&mut self) -> Result<AssignStmt, Vec<Diagnostic>> {
        let (fortran_name, canonical_name, name_span) =
            self.expect_local_ident("expected assignment target")?;
        let Some(local) = self.locals.get(&canonical_name).cloned() else {
            return Err(vec![Diagnostic::error(
                format!("assignment to undeclared Fortran local '{fortran_name}'"),
                Some(name_span),
            )]);
        };
        self.expect(TokenKind::Equals, "expected '=' in assignment")?;
        let expr_tokens = self.collect_expr_tokens_until_statement_boundary()?;

        Ok(AssignStmt {
            fortran_name,
            c_name: local.c_name,
            fortran_expr: format_fortran_expr(&expr_tokens, &self.locals),
            c_expr: translate_expr_to_c(&expr_tokens, &self.locals)?,
        })
    }

    fn parse_optional_implicit_none(&mut self) -> Result<bool, Vec<Diagnostic>> {
        if !self.matches(&TokenKind::Implicit) {
            return Ok(false);
        }
        self.expect(TokenKind::None, "expected none after implicit")?;
        Ok(true)
    }

    fn collect_expr_tokens_until_stop_end(&mut self) -> Result<Vec<Token>, Vec<Diagnostic>> {
        self.collect_expr_tokens(|parser| {
            parser.peek_kind_is(&TokenKind::Integer)
                || parser.peek_kind_is(&TokenKind::Stop)
                || parser.peek_kind_is(&TokenKind::End)
                || parser.peek_assignment_start()
        })
    }

    fn collect_expr_tokens_until_statement_boundary(
        &mut self,
    ) -> Result<Vec<Token>, Vec<Diagnostic>> {
        self.collect_expr_tokens(|parser| {
            parser.peek_kind_is(&TokenKind::Integer)
                || parser.peek_kind_is(&TokenKind::Stop)
                || parser.peek_kind_is(&TokenKind::End)
                || parser.peek_assignment_start()
        })
    }

    fn collect_expr_tokens<F>(&mut self, mut is_boundary: F) -> Result<Vec<Token>, Vec<Diagnostic>>
    where
        F: FnMut(&Self) -> bool,
    {
        let mut depth = 0usize;
        let mut expr_tokens = Vec::new();

        while let Some(token) = self.peek() {
            if depth == 0 && is_boundary(self) {
                break;
            }
            match token.kind {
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
                "expected Integer expression in stop statement",
                self.current_span(),
            )]);
        }

        Ok(expr_tokens)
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

    fn expect_main_ident(&mut self) -> Result<String, Vec<Diagnostic>> {
        match self.advance() {
            Some(Token {
                kind: TokenKind::Ident(value),
                ..
            }) if value.eq_ignore_ascii_case("main") => Ok("main".to_owned()),
            Some(token) => Err(vec![Diagnostic::error(
                "expected program name 'main'",
                Some(token.span),
            )]),
            None => Err(vec![Diagnostic::error(
                "expected program name 'main'",
                self.previous_span(),
            )]),
        }
    }

    fn optional_ident(&mut self) -> Result<Option<String>, Vec<Diagnostic>> {
        match self.peek() {
            Some(Token {
                kind: TokenKind::Ident(_),
                ..
            }) => {
                let Some(Token {
                    kind: TokenKind::Ident(value),
                    ..
                }) = self.advance()
                else {
                    unreachable!();
                };
                Ok(Some(value))
            }
            _ => Ok(None),
        }
    }

    fn expect_local_ident(
        &mut self,
        message: &str,
    ) -> Result<(String, String, Span), Vec<Diagnostic>> {
        match self.advance() {
            Some(Token {
                kind: TokenKind::Ident(value),
                span,
                ..
            }) => {
                let canonical = canonical_local_name(&value);
                Ok((canonical.clone(), canonical, span))
            }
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

    fn peek_kind_is(&self, kind: &TokenKind) -> bool {
        self.peek().is_some_and(|token| token.kind == *kind)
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

fn canonical_local_name(value: &str) -> String {
    value.to_ascii_lowercase()
}

fn format_fortran_expr(tokens: &[Token], locals: &BTreeMap<String, LocalInfo>) -> String {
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
            TokenKind::Number(_) | TokenKind::Ident(_) => {
                if previous_wants_space {
                    output.push(' ');
                }
                match &token.kind {
                    TokenKind::Ident(value) => {
                        let canonical = canonical_local_name(value);
                        if locals.contains_key(&canonical) {
                            output.push_str(&canonical);
                        } else {
                            output.push_str(&token.text);
                        }
                    }
                    _ => output.push_str(&token.text),
                }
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
    validate_expr_syntax(tokens, "Fortran", locals)?;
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
            TokenKind::Ident(ref value) => {
                let canonical = canonical_local_name(value);
                let Some(local) = locals.get(&canonical) else {
                    return Err(vec![Diagnostic::error(
                        format!("use of undeclared Fortran local '{value}'"),
                        Some(token.span.clone()),
                    )]);
                };
                output.push_str(&local.c_name);
            }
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
                    "unsupported token in Fortran expression",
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
        match token.kind {
            TokenKind::Number(value) => {
                if !expect_operand {
                    return Err(vec![Diagnostic::error(
                        format!("expected operator before value in {language} expression"),
                        Some(token.span.clone()),
                    )]);
                }
                if value > 2_147_483_648 {
                    return Err(vec![Diagnostic::error(
                        format!(
                            "integer literal is outside the signed 32-bit range in {language} expression"
                        ),
                        Some(token.span.clone()),
                    )]);
                }
                expect_operand = false;
            }
            TokenKind::Ident(ref value) => {
                if !expect_operand {
                    return Err(vec![Diagnostic::error(
                        format!("expected operator before value in {language} expression"),
                        Some(token.span.clone()),
                    )]);
                }
                let canonical = canonical_local_name(value);
                if !locals.contains_key(&canonical) {
                    return Err(vec![Diagnostic::error(
                        format!("use of undeclared Fortran local '{value}'"),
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
            _ => {
                return Err(vec![Diagnostic::error(
                    "unsupported token in Fortran expression",
                    Some(token.span.clone()),
                )]);
            }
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
    fn compiles_minimal_program_to_valid_wasm() {
        let output = compile("program main\n  stop 42\nend program main\n").expect("compile");
        wasmparser::Validator::new()
            .validate_all(&output.wasm)
            .expect("valid wasm");
        assert_eq!(output.diagnostics, Vec::new());
        assert!(output.metadata.wasm_bytes > 0);
    }

    #[test]
    fn accepts_comments_and_precedence() {
        let output = compile(
            "program main\n  ! arithmetic works\n  stop -(5 + 6) * 7 / 11\nend program main\n",
        )
        .expect("compile");
        assert!(output.metadata.instructions >= 5);
    }

    #[test]
    fn accepts_declarations_assignments_and_identifier_expressions() {
        let output = compile(
            "program main\n  implicit none\n  integer :: x = 40\n  integer :: y = 2\n  x = x + y\n  stop x\nend program main\n",
        )
        .expect("compile");
        wasmparser::Validator::new()
            .validate_all(&output.wasm)
            .expect("valid wasm");
    }

    #[test]
    fn accepts_case_insensitive_keywords() {
        compile("PROGRAM MAIN STOP 47 / 5 END PROGRAM MAIN").expect("compile");
    }

    #[test]
    fn accepts_case_insensitive_locals() {
        compile("program main INTEGER :: Value = 40 value = VALUE + 2 stop value end")
            .expect("compile");
    }

    #[test]
    fn accepts_optional_implicit_none() {
        compile("program main\n  implicit none\n  integer :: x = 1\n  stop x\nend")
            .expect("compile");
    }

    #[test]
    fn accepts_short_end_forms() {
        compile("program main stop 42 end").expect("compile");
        compile("program main stop 42 end program").expect("compile");
    }

    #[test]
    fn accepts_int32_min_literal() {
        compile("program main stop -2147483648 end program main").expect("compile");
    }

    #[test]
    fn rejects_wrong_program_name() {
        let diagnostics = lint("program answer\n  stop 1\nend program answer\n");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("main"));
    }

    #[test]
    fn rejects_mismatched_end_program_name() {
        let diagnostics = lint("program main\n  stop 1\nend program answer\n");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("end program name"));
    }

    #[test]
    fn rejects_bare_end_name() {
        let diagnostics = lint("program main\n  stop 1\nend main\n");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("expected program"));
    }

    #[test]
    fn rejects_malformed_expression() {
        let diagnostics = lint("program main\n  stop 1 2\nend program main\n");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("operator"));
    }

    #[test]
    fn rejects_use_before_declaration() {
        let diagnostics =
            lint("program main\n  integer :: x = y + 1\n  stop x\nend program main\n");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("undeclared Fortran local"));
    }

    #[test]
    fn rejects_duplicate_local_declaration_case_insensitively() {
        let diagnostics =
            lint("program main\n  integer :: X = 1\n  integer :: x = 2\n  stop x\nend");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("duplicate Fortran local"));
    }

    #[test]
    fn rejects_assignment_to_undeclared_local() {
        let diagnostics = lint("program main\n  x = 1\n  stop x\nend program main\n");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("undeclared Fortran local"));
    }

    #[test]
    fn rejects_unsupported_declaration_type() {
        let diagnostics = lint("program main\n  real :: x = 1\n  stop x\nend program main\n");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("stop"));
    }

    #[test]
    fn rejects_uninitialized_declaration() {
        let diagnostics = lint("program main\n  integer :: x\n  stop x\nend program main\n");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("'='"));
    }

    #[test]
    fn rejects_declaration_after_assignment() {
        let diagnostics = lint(
            "program main\n  integer :: x = 1\n  x = x + 1\n  integer :: y = 2\n  stop x + y\nend",
        );
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("stop"));
    }

    #[test]
    fn rejects_statement_after_stop() {
        let diagnostics =
            lint("program main\n  integer :: x = 1\n  stop x\n  x = 2\nend program main\n");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("end after stop"));
    }

    #[test]
    fn rejects_positive_literal_outside_i32_range() {
        let diagnostics = lint("program main\n  stop 2147483648\nend program main\n");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("signed 32-bit"));
    }

    #[test]
    fn formats_supported_programs() {
        assert_eq!(
            format("program MAIN stop 5+6*7 end program main\n"),
            "program main\n  stop 5 + 6 * 7\nend program main\n"
        );
        assert_eq!(
            format("program MAIN IMPLICIT NONE INTEGER :: Value=40 value=value+2 stop VALUE end\n"),
            "program main\n  implicit none\n  integer :: value = 40\n  value = value + 2\n  stop value\nend program main\n"
        );
    }

    #[test]
    fn language_info_examples_compile() {
        let info = language_info();
        assert_eq!(info.id, "fortran");
        assert!(!info.docs.examples.is_empty());
        serde_json::to_string(&info).expect("language info serializes");

        for example in examples() {
            compile(&example.source).expect("example compiles");
        }
    }
}
