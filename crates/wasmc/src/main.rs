use language_core::{CompileOutput, Diagnostic, LanguageInfo, Severity};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let mut args = env::args().skip(1);
    match args.next().as_deref() {
        Some("compile") => compile_command(args.collect()),
        Some("-h") | Some("--help") | None => {
            print_help();
            Ok(())
        }
        Some(command) => Err(format!("unknown command '{command}'")),
    }
}

fn compile_command(args: Vec<String>) -> Result<(), String> {
    let parsed = CompileArgs::parse(args)?;
    let source = fs::read_to_string(&parsed.source_path)
        .map_err(|error| format!("failed to read {}: {error}", parsed.source_path.display()))?;

    let language = get_language(&parsed.language)?;
    let result = match (language.compile)(&source) {
        Ok(output) => output,
        Err(diagnostics) => {
            print_diagnostics(&parsed.source_path, &diagnostics);
            return Err("compilation failed".to_owned());
        }
    };

    if !result.diagnostics.is_empty() {
        print_diagnostics(&parsed.source_path, &result.diagnostics);
    }

    let output_prefix = parsed.output_prefix.unwrap_or_else(|| {
        let mut path = parsed.source_path.clone();
        path.set_extension("");
        path
    });
    let wasm_path = output_prefix.with_extension("wasm");
    let js_path = output_prefix.with_extension("js");

    fs::write(&wasm_path, &result.wasm)
        .map_err(|error| format!("failed to write {}: {error}", wasm_path.display()))?;
    let wasm_file_name = adapter_core::wasm_file_name(&wasm_path);
    let bindings = adapter_core::adapter_for_language(&language.info, &wasm_file_name)
        .ok_or_else(|| format!("no adapter generator for {}", language.info.id))?;
    fs::write(&js_path, bindings)
        .map_err(|error| format!("failed to write {}: {error}", js_path.display()))?;

    println!(
        "compiled {} as {} ({} bytes)",
        parsed.source_path.display(),
        language.info.name,
        result.metadata.wasm_bytes
    );
    println!("wasm: {}", wasm_path.display());
    println!("js:   {}", js_path.display());

    Ok(())
}

struct CompileArgs {
    language: String,
    source_path: PathBuf,
    output_prefix: Option<PathBuf>,
}

impl CompileArgs {
    fn parse(args: Vec<String>) -> Result<Self, String> {
        let mut output_prefix = None;
        let mut positional = Vec::new();
        let mut index = 0;

        while index < args.len() {
            match args[index].as_str() {
                "-o" | "--output" => {
                    index += 1;
                    let Some(value) = args.get(index) else {
                        return Err("expected path after -o".to_owned());
                    };
                    output_prefix = Some(PathBuf::from(value));
                }
                "-h" | "--help" => {
                    print_help();
                    return Err("help requested".to_owned());
                }
                value if value.starts_with('-') => {
                    return Err(format!("unknown option '{value}'"));
                }
                value => positional.push(value.to_owned()),
            }
            index += 1;
        }

        if positional.len() != 2 {
            return Err("usage: wasmc compile <language> <file> [-o <output-prefix>]".to_owned());
        }

        Ok(Self {
            language: positional.remove(0),
            source_path: PathBuf::from(positional.remove(0)),
            output_prefix,
        })
    }
}

struct Language {
    info: LanguageInfo,
    compile: fn(&str) -> Result<CompileOutput, Vec<Diagnostic>>,
}

fn get_language(language: &str) -> Result<Language, String> {
    match normalize_language(language).as_str() {
        "brainfuck" => Ok(Language {
            info: brainfuck::language_info(),
            compile: brainfuck::compile,
        }),
        "tinybasic" => Ok(Language {
            info: tinybasic::language_info(),
            compile: tinybasic::compile,
        }),
        _ => Err(format!(
            "unknown language '{language}'. supported languages: brainfuck, tinybasic"
        )),
    }
}

fn normalize_language(language: &str) -> String {
    language
        .chars()
        .filter(|ch| *ch != '-' && *ch != '_' && !ch.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect()
}

fn print_diagnostics(path: &Path, diagnostics: &[Diagnostic]) {
    for diagnostic in diagnostics {
        let severity = match diagnostic.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => "info",
        };
        if let Some(span) = &diagnostic.span {
            eprintln!(
                "{}:{}..{}: {}: {}",
                path.display(),
                span.start,
                span.end,
                severity,
                diagnostic.message
            );
        } else {
            eprintln!("{}: {}: {}", path.display(), severity, diagnostic.message);
        }
    }
}

fn print_help() {
    println!(
        "wasmc\n\nUsage:\n  wasmc compile <language> <file> [-o <output-prefix>]\n\nLanguages:\n  brainfuck\n  tinybasic\n\nOutputs:\n  <prefix>.wasm\n  <prefix>.js"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compile_writes_brainfuck_wasm_and_js() {
        let dir = test_dir("brainfuck");
        let source = dir.join("answer.bf");
        fs::write(&source, "++++++++++++++++++++++++++++++++++++++++++.").expect("write source");

        compile_command(vec![
            "brainfuck".to_owned(),
            source.to_string_lossy().into_owned(),
        ])
        .expect("compile brainfuck");

        assert!(dir.join("answer.wasm").exists());
        let js = fs::read_to_string(dir.join("answer.js")).expect("read js");
        assert!(js.contains("BrainfuckProgram"));

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn compile_writes_tinybasic_wasm_and_js_with_output_prefix() {
        let dir = test_dir("tinybasic");
        let source = dir.join("answer.bas");
        let prefix = dir.join("build").join("answer");
        fs::create_dir_all(prefix.parent().expect("prefix parent")).expect("create output dir");
        fs::write(&source, "10 PRINT 42\n20 END\n").expect("write source");

        compile_command(vec![
            "tiny-basic".to_owned(),
            source.to_string_lossy().into_owned(),
            "-o".to_owned(),
            prefix.to_string_lossy().into_owned(),
        ])
        .expect("compile tinybasic");

        assert!(prefix.with_extension("wasm").exists());
        let js = fs::read_to_string(prefix.with_extension("js")).expect("read js");
        assert!(js.contains("TinyBasicProgram"));
        assert!(js.contains("Status"));

        let _ = fs::remove_dir_all(dir);
    }

    fn test_dir(name: &str) -> PathBuf {
        let path = env::temp_dir().join(format!(
            "wasmc-test-{name}-{}-{}",
            std::process::id(),
            unique_suffix()
        ));
        fs::create_dir_all(&path).expect("create test dir");
        path
    }

    fn unique_suffix() -> u128 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system time")
            .as_nanos()
    }
}
