use language_core::{
    CompileOutput, Diagnostic, LanguageDocs, LanguageExample, LanguageFeature, LanguageInfo,
    LanguageLimitation, LanguageRuntimeContract, LimitationCategory, LimitationStatus,
    RuntimeExport, Span,
};
use std::collections::HashSet;

pub fn language_info() -> LanguageInfo {
    LanguageInfo {
        id: "cpp".to_owned(),
        name: "C++".to_owned(),
        extensions: vec![
            "cpp".to_owned(),
            "cc".to_owned(),
            "cxx".to_owned(),
            "C".to_owned(),
        ],
        capabilities: vec!["compile".to_owned(), "format".to_owned(), "lint".to_owned()],
        docs: language_docs(),
    }
}

pub fn examples() -> Vec<LanguageExample> {
    vec![
        LanguageExample {
            id: "return-42".to_owned(),
            title: "Return 42".to_owned(),
            description: "A minimal C++ entry point returning an integer exit code.".to_owned(),
            source: "int main() {\n  return 42;\n}\n".to_owned(),
            stdin: String::new(),
            expected_stdout: "42".to_owned(),
        },
        LanguageExample {
            id: "locals".to_owned(),
            title: "Auto locals, assignment, and if".to_owned(),
            description: "Uses C++ comments, inferred integer locals, assignment, a braced if statement, and identifier expressions."
                .to_owned(),
            source: "int main(void) {\n  // C++ infers auto locals as i32 in v3.\n  auto x = 40;\n  auto y = 2;\n  if (y) {\n    x = x + y;\n  }\n  return x;\n}\n"
                .to_owned(),
            stdin: String::new(),
            expected_stdout: "42".to_owned(),
        },
    ]
}

fn language_docs() -> LanguageDocs {
    LanguageDocs {
        summary: "A compact C++-to-WebAssembly compiler for one-file integer programs.".to_owned(),
        description: "Compiles a deliberately tiny C++ subset directly into a WebAssembly binary. The current slice accepts int main with local int or auto declarations, simple assignments, braced if/else statements, a final return expression, and C++ line/block comments. It preserves the C++ compiler slot without claiming standard library, class, template, overload, or namespace support."
            .to_owned(),
        features: vec![
            LanguageFeature {
                title: "C++ entry point".to_owned(),
                description: "Accepts int main() or int main(void) with a compact statement body.".to_owned(),
            },
            LanguageFeature {
                title: "Local integers".to_owned(),
                description: "Supports int and auto local declarations with initializers, assignments to existing locals, and identifier references in expressions.".to_owned(),
            },
            LanguageFeature {
                title: "Auto declarations".to_owned(),
                description: "Infers auto local declarations as the same i32 value type used by this miniature C++ subset.".to_owned(),
            },
            LanguageFeature {
                title: "If statements".to_owned(),
                description: "Supports the same braced if (expr) and optional else form as the C subset.".to_owned(),
            },
            LanguageFeature {
                title: "Integer expressions".to_owned(),
                description: "Supports decimal i32 literals, identifiers, parentheses, unary plus/minus, and + - * / operators.".to_owned(),
            },
            LanguageFeature {
                title: "C++ comments".to_owned(),
                description: "Supports // line comments and /* block comments */ before compiling.".to_owned(),
            },
        ],
        limitations: vec![
            LanguageLimitation {
                category: LimitationCategory::Syntax,
                status: LimitationStatus::Partial,
                title: "Mostly C-compatible starter subset".to_owned(),
                description: "Only int main with int or auto declarations, assignments, braced if/else statements, and one final return expression is accepted.".to_owned(),
                full_language_behavior: "C++ supports declarations, objects, references, overload resolution, namespaces, classes, templates, exceptions, lambdas, modules, and more.".to_owned(),
                workaround: "Keep examples to C-compatible integer code until later C++ passes add C++-specific constructs.".to_owned(),
            },
            LanguageLimitation {
                category: LimitationCategory::Types,
                status: LimitationStatus::Partial,
                title: "Only signed 32-bit int".to_owned(),
                description: "All expression values are compiled as WebAssembly i32 operations.".to_owned(),
                full_language_behavior: "C++ has a rich type system, overloadable operators, conversions, references, cv-qualification, and implementation-defined integer details.".to_owned(),
                workaround: "Use small integer examples that fit signed 32-bit arithmetic.".to_owned(),
            },
            LanguageLimitation {
                category: LimitationCategory::StandardLibrary,
                status: LimitationStatus::Unsupported,
                title: "No preprocessor or standard library".to_owned(),
                description: "Includes, macros, iostream, constexpr evaluation, and library calls are not implemented yet.".to_owned(),
                full_language_behavior: "Practical C++ compilation normally includes preprocessing, headers, object files, runtime support, and linked libraries.".to_owned(),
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
            input: "No stdin is read in the current C++ subset.".to_owned(),
            output: "The JavaScript adapter reports run() as an exitCode number.".to_owned(),
        },
    }
}

pub fn compile(source: &str) -> Result<CompileOutput, Vec<Diagnostic>> {
    let stripped = strip_comments(source)?;
    cmini::compile(&rewrite_auto_declarations(&stripped).source)
}

pub fn lint(source: &str) -> Vec<Diagnostic> {
    match compile(source) {
        Ok(output) => output.diagnostics,
        Err(diagnostics) => diagnostics,
    }
}

pub fn format(source: &str) -> String {
    match strip_comments(source).and_then(|stripped| {
        let rewrite = rewrite_auto_declarations(&stripped);
        cmini::compile(&rewrite.source).map(|_| rewrite)
    }) {
        Ok(rewrite) => {
            restore_auto_declarations(&cmini::format(&rewrite.source), &rewrite.auto_names)
        }
        Err(_) => source.trim().to_owned() + "\n",
    }
}

struct AutoRewrite {
    source: String,
    auto_names: HashSet<String>,
}

fn rewrite_auto_declarations(source: &str) -> AutoRewrite {
    let mut output = String::with_capacity(source.len());
    let mut auto_names = HashSet::new();
    let mut cursor = 0;

    while cursor < source.len() {
        let Some((start, ident, after_ident)) = read_identifier(source, cursor) else {
            output.push_str(&source[cursor..]);
            break;
        };

        output.push_str(&source[cursor..start]);
        if ident == "auto" {
            if let Some((name_start, name, after_name)) =
                read_identifier_after_whitespace(source, after_ident)
            {
                if next_non_whitespace(source, after_name) == Some('=') {
                    output.push_str("int ");
                    output.push_str(&source[after_ident..name_start]);
                    output.push_str(name);
                    auto_names.insert(name.to_owned());
                    cursor = after_name;
                    continue;
                }
            }
        }

        output.push_str(ident);
        cursor = after_ident;
    }

    AutoRewrite {
        source: output,
        auto_names,
    }
}

fn restore_auto_declarations(formatted: &str, auto_names: &HashSet<String>) -> String {
    if auto_names.is_empty() {
        return formatted.to_owned();
    }

    let mut output = String::with_capacity(formatted.len());
    for line in formatted.lines() {
        if let Some(rest) = line.strip_prefix("  int ") {
            let name_end = rest
                .char_indices()
                .find_map(|(offset, ch)| (!is_identifier_continue(ch)).then_some(offset))
                .unwrap_or(rest.len());
            if auto_names.contains(&rest[..name_end]) {
                output.push_str("  auto ");
                output.push_str(rest);
                output.push('\n');
                continue;
            }
        }
        output.push_str(line);
        output.push('\n');
    }
    output
}

fn read_identifier(source: &str, start: usize) -> Option<(usize, &str, usize)> {
    let mut iter = source[start..].char_indices().peekable();
    while let Some((offset, ch)) = iter.next() {
        if !is_identifier_start(ch) {
            continue;
        }
        let ident_start = start + offset;
        let mut ident_end = ident_start + ch.len_utf8();
        while let Some((next_offset, next_ch)) = iter.peek().copied() {
            if !is_identifier_continue(next_ch) {
                break;
            }
            ident_end = start + next_offset + next_ch.len_utf8();
            iter.next();
        }
        return Some((ident_start, &source[ident_start..ident_end], ident_end));
    }
    None
}

fn read_identifier_after_whitespace(source: &str, start: usize) -> Option<(usize, &str, usize)> {
    let offset = source[start..]
        .char_indices()
        .find_map(|(offset, ch)| (!ch.is_whitespace()).then_some(offset))?;
    let ident_start = start + offset;
    let mut chars = source[ident_start..].char_indices();
    let (_, first) = chars.next()?;
    if !is_identifier_start(first) {
        return None;
    }
    let mut ident_end = ident_start + first.len_utf8();
    for (offset, ch) in chars {
        if !is_identifier_continue(ch) {
            break;
        }
        ident_end = ident_start + offset + ch.len_utf8();
    }
    Some((ident_start, &source[ident_start..ident_end], ident_end))
}

fn next_non_whitespace(source: &str, start: usize) -> Option<char> {
    source[start..].chars().find(|ch| !ch.is_whitespace())
}

fn is_identifier_start(ch: char) -> bool {
    ch == '_' || ch.is_ascii_alphabetic()
}

fn is_identifier_continue(ch: char) -> bool {
    ch == '_' || ch.is_ascii_alphanumeric()
}

fn strip_comments(source: &str) -> Result<String, Vec<Diagnostic>> {
    let mut output = String::with_capacity(source.len());
    let mut chars = source.char_indices().peekable();

    while let Some((offset, ch)) = chars.next() {
        if ch != '/' {
            output.push(ch);
            continue;
        }

        match chars.peek().copied() {
            Some((_, '/')) => {
                chars.next();
                output.push(' ');
                output.push(' ');
                for (_, comment_ch) in chars.by_ref() {
                    if comment_ch == '\n' {
                        output.push('\n');
                        break;
                    }
                    output.push(' ');
                }
            }
            Some((_, '*')) => {
                chars.next();
                output.push(' ');
                output.push(' ');
                let mut closed = false;
                let mut previous_star = false;
                for (_, comment_ch) in chars.by_ref() {
                    output.push(if comment_ch == '\n' { '\n' } else { ' ' });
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
            }
            _ => output.push(ch),
        }
    }

    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use language_core::{Severity, Span};

    #[test]
    fn compiles_minimal_cpp_main_to_valid_wasm() {
        let output = compile("int main() { return 42; }").expect("compile");
        wasmparser::Validator::new()
            .validate_all(&output.wasm)
            .expect("valid wasm");
        assert!(output.metadata.wasm_bytes > 0);
    }

    #[test]
    fn accepts_cpp_comments() {
        compile("int main(void) { // result\n return 5 + /* gap */ 6 * 7; }").expect("compile");
    }

    #[test]
    fn accepts_locals_assignments_and_comments() {
        let output = compile(
            "int main(void) {\n  // local declarations\n  int x = 40;\n  int y = 2;\n  x = x + y;\n  return x;\n}\n",
        )
        .expect("compile");
        wasmparser::Validator::new()
            .validate_all(&output.wasm)
            .expect("valid wasm");
        assert!(output.metadata.instructions >= 8);
    }

    #[test]
    fn accepts_auto_locals() {
        let output = compile(
            "int main(void) {\n  auto x = 40;\n  auto y = 2;\n  x = x + y;\n  return x;\n}\n",
        )
        .expect("compile");
        wasmparser::Validator::new()
            .validate_all(&output.wasm)
            .expect("valid wasm");
        assert!(output.metadata.instructions >= 8);
    }

    #[test]
    fn accepts_auto_with_comments() {
        compile(
            "int main(void) {\n  // before auto\n  auto /* inferred */ x = 40;\n  return x;\n}\n",
        )
        .expect("compile");
    }

    #[test]
    fn accepts_c_compatible_if_else() {
        compile(
            "int main(void) {\n  auto x = 1;\n  if (x) {\n    x = 42;\n  } else {\n    x = 0;\n  }\n  return x;\n}\n",
        )
        .expect("compile");
    }

    #[test]
    fn rejects_auto_without_initializer() {
        let diagnostics = lint("int main(void) { auto x; return 1; }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
    }

    #[test]
    fn rejects_unsupported_auto_forms() {
        for source in [
            "auto main() { return 1; }",
            "int main(void) { auto x = 1, y = 2; return x; }",
            "int main(void) { auto x = {1}; return x; }",
            "int main(void) { auto x = y; return x; }",
            "int main(void) { auto x = 1; int x = 2; return x; }",
        ] {
            let diagnostics = lint(source);
            assert_eq!(diagnostics.len(), 1, "{source}");
            assert_eq!(diagnostics[0].severity, Severity::Error, "{source}");
        }
    }

    #[test]
    fn preserves_diagnostic_spans_after_auto_rewrite() {
        let source = "int main(void) { auto x = 1; return missing; }";
        let diagnostics = lint(source);
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].span, Some(Span { start: 36, end: 43 }));

        let source = "int main(void) { auto x = 1; auto y = 2; return missing; }";
        let diagnostics = lint(source);
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].span, Some(Span { start: 48, end: 55 }));
    }

    #[test]
    fn rejects_undeclared_identifier() {
        let diagnostics = lint("int main(void) { return x; }");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("undeclared"));
    }

    #[test]
    fn reports_unterminated_block_comment() {
        let diagnostics = lint("int main() { /* nope */ return 1; /*");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("unterminated"));
    }

    #[test]
    fn formats_supported_programs() {
        assert_eq!(
            format("int main(){// comment\nauto x=40;if(x){x=x+2;}return x;}"),
            "int main(void) {\n  auto x = 40;\n  if (x) {\n    x = x + 2;\n  }\n  return x;\n}\n"
        );
    }

    #[test]
    fn rewrites_only_auto_declarations() {
        let rewrite = rewrite_auto_declarations(
            "int main(void) { auto x = 1; int automatic = x; return automatic; }",
        );
        assert!(rewrite.source.contains("int  x = 1"));
        assert!(rewrite.source.contains("int automatic = x"));
        assert!(rewrite.auto_names.contains("x"));
        assert!(!rewrite.auto_names.contains("automatic"));
    }

    #[test]
    fn language_info_examples_compile() {
        let info = language_info();
        assert_eq!(info.id, "cpp");
        assert_eq!(info.name, "C++");
        serde_json::to_string(&info).expect("language info serializes");

        for example in examples() {
            compile(&example.source).expect("example compiles");
        }
    }
}
