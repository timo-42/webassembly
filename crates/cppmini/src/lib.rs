use language_core::{
    CompileOutput, Diagnostic, LanguageDocs, LanguageExample, LanguageFeature, LanguageInfo,
    LanguageLimitation, LanguageRuntimeContract, LimitationCategory, LimitationStatus,
    RuntimeExport, Span,
};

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
            id: "comments-and-arithmetic".to_owned(),
            title: "Comments and arithmetic".to_owned(),
            description: "Uses C++ comments and integer operator precedence.".to_owned(),
            source: "int main(void) {\n  // C++ v1 keeps the body intentionally tiny.\n  return 6 * (7 + 1);\n}\n".to_owned(),
            stdin: String::new(),
            expected_stdout: "48".to_owned(),
        },
    ]
}

fn language_docs() -> LanguageDocs {
    LanguageDocs {
        summary: "A first-pass C++-to-WebAssembly compiler for one-file integer return programs."
            .to_owned(),
        description: "Compiles a deliberately tiny C++ subset directly into a WebAssembly binary. The first slice is a C-compatible int main program with one return expression, plus C++ line and block comments. It establishes the C++ compiler slot without claiming standard library, class, template, overload, or namespace support."
            .to_owned(),
        features: vec![
            LanguageFeature {
                title: "C++ entry point".to_owned(),
                description: "Accepts int main() or int main(void) with one return statement.".to_owned(),
            },
            LanguageFeature {
                title: "Integer expressions".to_owned(),
                description: "Supports decimal i32 literals, parentheses, unary plus/minus, and + - * / operators.".to_owned(),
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
                title: "C-compatible starter subset".to_owned(),
                description: "Only int main with one return expression is accepted.".to_owned(),
                full_language_behavior: "C++ supports declarations, objects, references, overload resolution, namespaces, classes, templates, exceptions, lambdas, modules, and more.".to_owned(),
                workaround: "Keep examples to simple return expressions until later C++ passes add statements, locals, and C++-specific constructs.".to_owned(),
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
    cmini::compile(&stripped)
}

pub fn lint(source: &str) -> Vec<Diagnostic> {
    match compile(source) {
        Ok(output) => output.diagnostics,
        Err(diagnostics) => diagnostics,
    }
}

pub fn format(source: &str) -> String {
    match strip_comments(source).and_then(|stripped| cmini::compile(&stripped).map(|_| stripped)) {
        Ok(stripped) => cmini::format(&stripped),
        Err(_) => source.trim().to_owned() + "\n",
    }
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
    use language_core::Severity;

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
    fn reports_unterminated_block_comment() {
        let diagnostics = lint("int main() { /* nope */ return 1; /*");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("unterminated"));
    }

    #[test]
    fn formats_supported_programs() {
        assert_eq!(
            format("int main(){// comment\nreturn 5+6*7;}"),
            "int main(void) {\n  return 5 + 6 * 7;\n}\n"
        );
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
