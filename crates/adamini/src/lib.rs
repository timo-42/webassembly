use std::collections::BTreeMap;

use language_core::{
    CompileOutput, Diagnostic, LanguageDocs, LanguageExample, LanguageFeature, LanguageInfo,
    LanguageLimitation, LanguageRuntimeContract, LimitationCategory, LimitationStatus,
    RuntimeExport, Span,
};

#[derive(Debug, Clone, PartialEq, Eq)]
enum TokenKind {
    Function,
    Return,
    Is,
    Begin,
    End,
    Mod,
    Ident(String),
    Number(i64),
    LParen,
    RParen,
    Plus,
    Minus,
    Star,
    Slash,
    Colon,
    Assign,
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
        id: "ada".to_owned(),
        name: "Ada".to_owned(),
        extensions: vec!["adb".to_owned(), "ada".to_owned()],
        capabilities: vec!["compile".to_owned(), "format".to_owned(), "lint".to_owned()],
        docs: language_docs(),
    }
}

pub fn examples() -> Vec<LanguageExample> {
    vec![
        LanguageExample {
            id: "return-42".to_owned(),
            title: "Return 42".to_owned(),
            description: "A minimal Ada function returning an Integer.".to_owned(),
            source: "function Main return Integer is\nbegin\n   return 42;\nend Main;\n"
                .to_owned(),
            stdin: String::new(),
            expected_stdout: "42".to_owned(),
        },
        LanguageExample {
            id: "locals-and-assignment".to_owned(),
            title: "Locals and assignment".to_owned(),
            description: "Uses Ada comments, Integer declarations, assignment, and identifier expressions.".to_owned(),
            source: "function Run return Integer is\n   Value : Integer := 40;\nbegin\n   -- Ada v2 supports straight-line Integer locals.\n   Value := Value + 2;\n   return Value;\nend Run;\n"
                .to_owned(),
            stdin: String::new(),
            expected_stdout: "42".to_owned(),
        },
    ]
}

fn language_docs() -> LanguageDocs {
    LanguageDocs {
        summary: "A compact Ada-to-WebAssembly compiler for one Integer-returning function."
            .to_owned(),
        description: "Parses a deliberately small Ada subset and lowers it through the shared C-subset backend to produce a WebAssembly binary. The current slice accepts one Main or Run function returning Integer, initialized Integer locals, assignments, and one final return expression."
            .to_owned(),
        features: vec![
            LanguageFeature {
                title: "Integer entry function".to_owned(),
                description: "Accepts one function Main return Integer or function Run return Integer body.".to_owned(),
            },
            LanguageFeature {
                title: "Integer expressions".to_owned(),
                description: "Supports decimal i32 literals, local identifiers, parentheses, unary plus/minus, and + - * / operators.".to_owned(),
            },
            LanguageFeature {
                title: "Straight-line locals".to_owned(),
                description: "Supports initialized Integer declarations before begin and assignment statements before the final return.".to_owned(),
            },
            LanguageFeature {
                title: "Ada line comments".to_owned(),
                description: "Supports Ada -- line comments before compiling.".to_owned(),
            },
        ],
        limitations: vec![
            LanguageLimitation {
                category: LimitationCategory::Syntax,
                status: LimitationStatus::Partial,
                title: "One function body".to_owned(),
                description: "Only one Main or Run function returning Integer is accepted.".to_owned(),
                full_language_behavior: "Ada supports library units, packages, procedures, declarations, representation clauses, generics, tasks, protected objects, exceptions, contracts, and more.".to_owned(),
                workaround: "Keep examples to one function with straight-line Integer locals until later Ada passes add control flow and richer declarations.".to_owned(),
            },
            LanguageLimitation {
                category: LimitationCategory::Types,
                status: LimitationStatus::Partial,
                title: "Only Integer-shaped i32 arithmetic".to_owned(),
                description: "All local and expression values are compiled as WebAssembly i32 operations.".to_owned(),
                full_language_behavior: "Ada has strong static typing, user-defined integer ranges, modular types, fixed and floating point types, overload resolution, and runtime checks.".to_owned(),
                workaround: "Use small Integer examples that fit signed 32-bit arithmetic.".to_owned(),
            },
            LanguageLimitation {
                category: LimitationCategory::Tooling,
                status: LimitationStatus::Unsupported,
                title: "No with/use clauses, packages, runtime, or standard library".to_owned(),
                description: "The compiler does not implement compilation units beyond the one function, GNAT project files, package specs/bodies, or Ada runtime support yet.".to_owned(),
                full_language_behavior: "Practical Ada compilation normally includes library unit naming, specs and bodies, elaboration, runtime checks, binder/linker steps, project files, and target runtime support.".to_owned(),
                workaround: "Use pure return-value examples for now.".to_owned(),
            },
        ],
        examples: examples(),
        runtime: LanguageRuntimeContract {
            description: "Generated modules export a run function that evaluates the source Main or Run body and returns its i32 result.".to_owned(),
            exports: vec![RuntimeExport {
                name: "run".to_owned(),
                signature: "() -> i32".to_owned(),
                description: "Runs the compiled Ada subset function body and returns its i32 value.".to_owned(),
            }],
            input: "No stdin is read in the current Ada subset.".to_owned(),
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
            let mut output = format!("function {} return Integer is\n", parsed.function_name);
            for declaration in &parsed.declarations {
                output.push_str("   ");
                output.push_str(&declaration.ada_name);
                output.push_str(" : Integer := ");
                output.push_str(&declaration.ada_expr);
                output.push_str(";\n");
            }
            output.push_str("begin\n");
            for assignment in &parsed.assignments {
                output.push_str("   ");
                output.push_str(&assignment.ada_name);
                output.push_str(" := ");
                output.push_str(&assignment.ada_expr);
                output.push_str(";\n");
            }
            output.push_str("   return ");
            output.push_str(&parsed.result.ada_expr);
            output.push_str(";\nend ");
            output.push_str(&parsed.function_name);
            output.push_str(";\n");
            output
        }
        Err(_) => source.trim().to_owned() + "\n",
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedFunction {
    function_name: String,
    declarations: Vec<DeclStmt>,
    assignments: Vec<AssignStmt>,
    result: ReturnStmt,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct DeclStmt {
    ada_name: String,
    canonical_name: String,
    c_name: String,
    ada_expr: String,
    c_expr: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct AssignStmt {
    ada_name: String,
    c_name: String,
    ada_expr: String,
    c_expr: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ReturnStmt {
    ada_expr: String,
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
            "unexpected tokens after Ada function",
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

        if ch == '-' && chars.peek().is_some_and(|(_, next)| *next == '-') {
            chars.next();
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
            ':' => {
                if let Some((_, '=')) = chars.peek().copied() {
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
                TokenKind::Colon
            }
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
                let lower = text.to_ascii_lowercase();
                let kind = match lower.as_str() {
                    "function" => TokenKind::Function,
                    "return" => TokenKind::Return,
                    "is" => TokenKind::Is,
                    "begin" => TokenKind::Begin,
                    "end" => TokenKind::End,
                    "mod" => TokenKind::Mod,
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
    fn parse_file(&mut self) -> Result<ParsedFunction, Vec<Diagnostic>> {
        self.expect(TokenKind::Function, "expected function declaration")?;
        let function_name = self.expect_entry_ident()?;
        self.expect(TokenKind::Return, "expected return type")?;
        self.expect_integer_type()?;
        self.expect(TokenKind::Is, "expected is before function body")?;

        let mut declarations = Vec::new();
        while !self.peek_kind_is(&TokenKind::Begin) {
            if self.peek().is_none() {
                return Err(vec![Diagnostic::error(
                    "expected begin before function body",
                    self.previous_span(),
                )]);
            }
            declarations.push(self.parse_declaration()?);
        }

        self.expect(TokenKind::Begin, "expected begin before return statement")?;

        let mut assignments = Vec::new();
        while !self.peek_kind_is(&TokenKind::Return) {
            if self.peek().is_none() {
                return Err(vec![Diagnostic::error(
                    "expected return statement",
                    self.previous_span(),
                )]);
            }
            assignments.push(self.parse_assignment()?);
        }

        self.expect(TokenKind::Return, "expected return statement")?;
        let expr_tokens = self.collect_expr_tokens()?;
        self.expect(TokenKind::Semicolon, "expected ';' after return expression")?;
        self.expect(TokenKind::End, "expected end after function body")?;
        if let Some(end_name) = self.optional_ident()? {
            if !end_name.eq_ignore_ascii_case(&function_name) {
                return Err(vec![Diagnostic::error(
                    format!("expected end {function_name}; to match function declaration"),
                    self.previous_span(),
                )]);
            }
        }
        self.expect(TokenKind::Semicolon, "expected ';' after end")?;

        Ok(ParsedFunction {
            function_name,
            declarations,
            assignments,
            result: ReturnStmt {
                ada_expr: format_ada_expr(&expr_tokens),
                c_expr: translate_expr_to_c(&expr_tokens, &self.locals)?,
            },
        })
    }

    fn parse_declaration(&mut self) -> Result<DeclStmt, Vec<Diagnostic>> {
        let (ada_name, name_span) = self.expect_local_ident("expected Ada local name")?;
        let canonical_name = canonical_local_name(&ada_name);
        if self.locals.contains_key(&canonical_name) {
            return Err(vec![Diagnostic::error(
                format!("duplicate Ada local '{ada_name}'"),
                Some(name_span),
            )]);
        }
        self.expect(TokenKind::Colon, "expected ':' in Ada declaration")?;
        self.expect_integer_type()?;
        self.expect(TokenKind::Assign, "expected ':=' in Ada declaration")?;
        let expr_tokens = self.collect_expr_tokens()?;
        self.expect(TokenKind::Semicolon, "expected ';' after declaration")?;

        let c_name = format!("a{}", self.locals.len());
        let declaration = DeclStmt {
            ada_name: canonical_display_name(&ada_name),
            canonical_name: canonical_name.clone(),
            c_name: c_name.clone(),
            ada_expr: format_ada_expr(&expr_tokens),
            c_expr: translate_expr_to_c(&expr_tokens, &self.locals)?,
        };
        self.locals.insert(canonical_name, LocalInfo { c_name });
        Ok(declaration)
    }

    fn parse_assignment(&mut self) -> Result<AssignStmt, Vec<Diagnostic>> {
        let (ada_name, name_span) = self.expect_local_ident("expected assignment target")?;
        let canonical_name = canonical_local_name(&ada_name);
        let Some(local) = self.locals.get(&canonical_name).cloned() else {
            return Err(vec![Diagnostic::error(
                format!("assignment to undeclared Ada local '{ada_name}'"),
                Some(name_span),
            )]);
        };
        self.expect(TokenKind::Assign, "expected ':=' in assignment")?;
        let expr_tokens = self.collect_expr_tokens()?;
        self.expect(TokenKind::Semicolon, "expected ';' after assignment")?;

        Ok(AssignStmt {
            ada_name: canonical_display_name(&ada_name),
            c_name: local.c_name,
            ada_expr: format_ada_expr(&expr_tokens),
            c_expr: translate_expr_to_c(&expr_tokens, &self.locals)?,
        })
    }

    fn collect_expr_tokens(&mut self) -> Result<Vec<Token>, Vec<Diagnostic>> {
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
                "expected Integer expression in function body",
                self.current_span(),
            )]);
        }

        Ok(expr_tokens)
    }

    fn expect_integer_type(&mut self) -> Result<(), Vec<Diagnostic>> {
        match self.advance() {
            Some(Token {
                kind: TokenKind::Ident(value),
                ..
            }) if value.eq_ignore_ascii_case("integer") => Ok(()),
            Some(token) => Err(vec![Diagnostic::error(
                "expected Integer return type",
                Some(token.span),
            )]),
            None => Err(vec![Diagnostic::error(
                "expected Integer return type",
                self.previous_span(),
            )]),
        }
    }

    fn expect_entry_ident(&mut self) -> Result<String, Vec<Diagnostic>> {
        match self.advance() {
            Some(Token {
                kind: TokenKind::Ident(value),
                ..
            }) if value.eq_ignore_ascii_case("main") || value.eq_ignore_ascii_case("run") => {
                Ok(canonical_entry_name(&value))
            }
            Some(token) => Err(vec![Diagnostic::error(
                "expected function name 'Main' or 'Run'",
                Some(token.span),
            )]),
            None => Err(vec![Diagnostic::error(
                "expected function name 'Main' or 'Run'",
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

fn canonical_entry_name(value: &str) -> String {
    if value.eq_ignore_ascii_case("main") {
        "Main".to_owned()
    } else {
        "Run".to_owned()
    }
}

fn canonical_local_name(value: &str) -> String {
    value.to_ascii_lowercase()
}

fn canonical_display_name(value: &str) -> String {
    let mut chars = value.chars();
    match chars.next() {
        Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
        None => value.to_owned(),
    }
}

fn format_ada_expr(tokens: &[Token]) -> String {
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
            TokenKind::Plus
            | TokenKind::Minus
            | TokenKind::Star
            | TokenKind::Slash
            | TokenKind::Mod => {
                if !output.ends_with(' ') && !output.ends_with('(') {
                    output.push(' ');
                }
                output.push_str(match token.kind {
                    TokenKind::Plus => "+",
                    TokenKind::Minus => "-",
                    TokenKind::Star => "*",
                    TokenKind::Slash => "/",
                    TokenKind::Mod => "mod",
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
            TokenKind::Ident(ref value) => {
                if previous_wants_space {
                    output.push(' ');
                }
                output.push_str(&canonical_display_name(value));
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
    validate_expr_syntax(tokens, "Ada", locals)?;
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
            TokenKind::Mod => {
                return Err(vec![Diagnostic::error(
                    "Ada subset does not implement mod yet",
                    Some(token.span.clone()),
                )]);
            }
            TokenKind::Ident(value) => {
                let canonical_name = canonical_local_name(value);
                let local = locals.get(&canonical_name).expect("validated identifier");
                output.push_str(&local.c_name);
            }
            _ => {
                return Err(vec![Diagnostic::error(
                    "unsupported token in Ada expression",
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
                    | TokenKind::Mod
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
                        format!("integer literal is outside the signed 32-bit range in {language} expression"),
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
                let canonical_name = canonical_local_name(value);
                if !locals.contains_key(&canonical_name) {
                    return Err(vec![Diagnostic::error(
                        format!("use of undeclared Ada local '{value}'"),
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
            TokenKind::Plus
            | TokenKind::Minus
            | TokenKind::Star
            | TokenKind::Slash
            | TokenKind::Mod => {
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
                    "unsupported token in Ada expression",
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
    fn compiles_minimal_main_to_valid_wasm() {
        let output = compile("function Main return Integer is\nbegin\n   return 42;\nend Main;\n")
            .expect("compile");
        wasmparser::Validator::new()
            .validate_all(&output.wasm)
            .expect("valid wasm");
        assert_eq!(output.diagnostics, Vec::new());
        assert!(output.metadata.wasm_bytes > 0);
    }

    #[test]
    fn accepts_run_with_comments_and_precedence() {
        let output = compile(
            "function Run return Integer is\nbegin\n   -- arithmetic works\n   return -(5 + 6) * 7 / 11;\nend Run;\n",
        )
        .expect("compile");
        assert!(output.metadata.instructions >= 5);
    }

    #[test]
    fn accepts_case_insensitive_keywords() {
        compile("FUNCTION run RETURN integer IS BEGIN RETURN 47; END run;").expect("compile");
    }

    #[test]
    fn accepts_omitted_end_identifier() {
        compile("function Run return Integer is begin return 42; end;").expect("compile");
    }

    #[test]
    fn accepts_int32_min_literal() {
        compile("function Run return Integer is begin return -2147483648; end Run;")
            .expect("compile");
    }

    #[test]
    fn accepts_declarations_assignments_and_identifier_expressions() {
        let output = compile(
            "function Main return Integer is\n   X : Integer := 40;\n   Y : Integer := 2;\nbegin\n   X := X + Y;\n   return X;\nend Main;\n",
        )
        .expect("compile");
        wasmparser::Validator::new()
            .validate_all(&output.wasm)
            .expect("valid wasm");
        assert!(output.metadata.wasm_bytes > 0);
    }

    #[test]
    fn accepts_case_insensitive_locals() {
        compile("function Main return Integer is X : Integer := 40; begin x := X + 2; return x; end Main;")
            .expect("compile");
    }

    #[test]
    fn rejects_wrong_function_name() {
        let diagnostics = lint("function Answer return Integer is begin return 1; end Answer;\n");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("Main"));
    }

    #[test]
    fn rejects_mismatched_end_identifier() {
        let diagnostics = lint("function Main return Integer is begin return 1; end Run;");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("end Main"));
    }

    #[test]
    fn rejects_unknown_end_identifier_for_run() {
        let diagnostics = lint("function Run return Integer is begin return 1; end Foo;");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("end Run"));
    }

    #[test]
    fn rejects_malformed_expression() {
        let diagnostics = lint("function Main return Integer is begin return 1 2; end Main;");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("operator"));
    }

    #[test]
    fn rejects_positive_literal_outside_i32_range() {
        let diagnostics =
            lint("function Main return Integer is begin return 2147483648; end Main;");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("signed 32-bit"));
    }

    #[test]
    fn rejects_mod_until_backend_support_exists() {
        let diagnostics = lint("function Run return Integer is begin return 7 mod 4; end Run;");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("mod"));
    }

    #[test]
    fn rejects_use_before_declaration() {
        let diagnostics =
            lint("function Main return Integer is X : Integer := Y + 1; begin return X; end Main;");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("undeclared"));
    }

    #[test]
    fn rejects_duplicate_local_declaration_case_insensitively() {
        let diagnostics = lint(
            "function Main return Integer is X : Integer := 1; x : Integer := 2; begin return X; end Main;",
        );
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("duplicate"));
    }

    #[test]
    fn rejects_assignment_to_undeclared_local() {
        let diagnostics = lint("function Main return Integer is begin X := 2; return X; end Main;");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("undeclared"));
    }

    #[test]
    fn rejects_unsupported_declaration_type() {
        let diagnostics =
            lint("function Main return Integer is X : Natural := 1; begin return X; end Main;");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("Integer"));
    }

    #[test]
    fn rejects_uninitialized_declaration() {
        let diagnostics =
            lint("function Main return Integer is X : Integer; begin return X; end Main;");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains(":="));
    }

    #[test]
    fn rejects_declaration_after_begin() {
        let diagnostics =
            lint("function Main return Integer is begin X : Integer := 1; return X; end Main;");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("undeclared"));
    }

    #[test]
    fn rejects_statement_after_return() {
        let diagnostics = lint("function Main return Integer is begin return 1; X := 2; end Main;");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("end"));
    }

    #[test]
    fn formats_supported_programs() {
        assert_eq!(
            format("function run return integer is begin return 5+6*7; end run;\n"),
            "function Run return Integer is\nbegin\n   return 5 + 6 * 7;\nend Run;\n"
        );
        assert_eq!(
            format(
                "function main return integer is x:integer:=1; y:integer:=x+1; begin x:=y+40; return x; end main;\n"
            ),
            "function Main return Integer is\n   X : Integer := 1;\n   Y : Integer := X + 1;\nbegin\n   X := Y + 40;\n   return X;\nend Main;\n"
        );
    }

    #[test]
    fn language_info_examples_compile() {
        let info = language_info();
        assert_eq!(info.id, "ada");
        assert!(!info.docs.examples.is_empty());
        serde_json::to_string(&info).expect("language info serializes");

        for example in examples() {
            compile(&example.source).expect("example compiles");
        }
    }
}
