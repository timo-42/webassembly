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
        "ada" => Ok(Language {
            info: adamini::language_info(),
            compile: adamini::compile,
        }),
        "assembly" | "asm" | "s" => Ok(Language {
            info: asmmini::language_info(),
            compile: asmmini::compile,
        }),
        "brainfuck" => Ok(Language {
            info: brainfuck::language_info(),
            compile: brainfuck::compile,
        }),
        "c" => Ok(Language {
            info: cmini::language_info(),
            compile: cmini::compile,
        }),
        "cpp" | "c++" | "cxx" => Ok(Language {
            info: cppmini::language_info(),
            compile: cppmini::compile,
        }),
        "fortran" | "f90" | "f95" | "f03" | "f08" => Ok(Language {
            info: fortranmini::language_info(),
            compile: fortranmini::compile,
        }),
        "go" | "golang" => Ok(Language {
            info: gomini::language_info(),
            compile: gomini::compile,
        }),
        "objectivec" | "objc" | "objcm" | "m" => Ok(Language {
            info: objcmini::language_info(),
            compile: objcmini::compile,
        }),
        "objectpascal" | "delphi" | "pascal" | "pas" => Ok(Language {
            info: pasmini::language_info(),
            compile: pasmini::compile,
        }),
        "rust" | "rs" => Ok(Language {
            info: rustmini::language_info(),
            compile: rustmini::compile,
        }),
        "swift" => Ok(Language {
            info: swiftmini::language_info(),
            compile: swiftmini::compile,
        }),
        "tinybasic" => Ok(Language {
            info: tinybasic::language_info(),
            compile: tinybasic::compile,
        }),
        _ => Err(format!(
            "unknown language '{language}'. supported languages: ada, assembly, brainfuck, c, cpp, fortran, go, objectivec, objectpascal, rust, swift, tinybasic"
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
        "wasmc\n\nUsage:\n  wasmc compile <language> <file> [-o <output-prefix>]\n\nLanguages:\n  ada\n  assembly\n  brainfuck\n  c\n  cpp\n  fortran\n  go\n  objectivec\n  objectpascal\n  rust\n  swift\n  tinybasic\n\nOutputs:\n  <prefix>.wasm\n  <prefix>.js"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compile_writes_ada_wasm_and_js() {
        let dir = test_dir("ada");
        let source = dir.join("answer.adb");
        fs::write(
            &source,
            "function Main return Integer is\n    Value : Integer := 40;\nbegin\n    Value := Value + 2;\n    return Value;\nend Main;\n",
        )
        .expect("write source");

        compile_command(vec![
            "ada".to_owned(),
            source.to_string_lossy().into_owned(),
        ])
        .expect("compile ada");

        assert!(dir.join("answer.wasm").exists());
        let js = fs::read_to_string(dir.join("answer.js")).expect("read js");
        assert!(js.contains("AdaProgram"));
        assert!(js.contains("exitCode"));

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn compile_writes_assembly_wasm_and_js() {
        let dir = test_dir("assembly");
        let source = dir.join("answer.asm");
        fs::write(
            &source,
            "global main\nmain:\n  ; Assembly comments are supported.\n  mov eax, 40\n  mov ebx, 2\n  add eax, ebx\n  ret\n",
        )
        .expect("write source");

        compile_command(vec![
            "asm".to_owned(),
            source.to_string_lossy().into_owned(),
        ])
        .expect("compile assembly");

        assert!(dir.join("answer.wasm").exists());
        let js = fs::read_to_string(dir.join("answer.js")).expect("read js");
        assert!(js.contains("AssemblyProgram"));
        assert!(js.contains("exitCode"));

        let _ = fs::remove_dir_all(dir);
    }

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

    #[test]
    fn compile_writes_c_wasm_and_js() {
        let dir = test_dir("c");
        let source = dir.join("answer.c");
        fs::write(
            &source,
            "int main(void) {\n  // C comments, locals, and if are supported.\n  int x = 40;\n  if (x) {\n    x = x + 2;\n  }\n  return x;\n}\n",
        )
        .expect("write source");

        compile_command(vec!["c".to_owned(), source.to_string_lossy().into_owned()])
            .expect("compile c");

        assert!(dir.join("answer.wasm").exists());
        let js = fs::read_to_string(dir.join("answer.js")).expect("read js");
        assert!(js.contains("CProgram"));
        assert!(js.contains("exitCode"));

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn compile_writes_cpp_wasm_and_js() {
        let dir = test_dir("cpp");
        let source = dir.join("answer.cpp");
        fs::write(
            &source,
            "int main() {\n  // C++ comments, auto locals, and C-compatible if are supported.\n  auto x = 40;\n  if (x) {\n    x = x + 2;\n  }\n  return x;\n}\n",
        )
        .expect("write source");

        compile_command(vec![
            "c++".to_owned(),
            source.to_string_lossy().into_owned(),
        ])
        .expect("compile cpp");

        assert!(dir.join("answer.wasm").exists());
        let js = fs::read_to_string(dir.join("answer.js")).expect("read js");
        assert!(js.contains("CppProgram"));
        assert!(js.contains("exitCode"));

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn compile_writes_fortran_wasm_and_js() {
        let dir = test_dir("fortran");
        let source = dir.join("answer.f90");
        fs::write(
            &source,
            "program main\n  implicit none\n  integer :: value = 40\n  ! Fortran comments are supported.\n  value = value + 2\n  stop value\nend program main\n",
        )
        .expect("write source");

        compile_command(vec![
            "fortran".to_owned(),
            source.to_string_lossy().into_owned(),
        ])
        .expect("compile fortran");

        assert!(dir.join("answer.wasm").exists());
        let js = fs::read_to_string(dir.join("answer.js")).expect("read js");
        assert!(js.contains("FortranProgram"));
        assert!(js.contains("exitCode"));

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn compile_writes_go_wasm_and_js() {
        let dir = test_dir("go");
        let source = dir.join("answer.go");
        fs::write(
            &source,
            "package main\n\nfunc run() int {\n    // Go comments and statement if blocks are supported.\n    value := 40\n    if value {\n        value = value + 2\n    }\n    return value\n}\n",
        )
        .expect("write source");

        compile_command(vec!["go".to_owned(), source.to_string_lossy().into_owned()])
            .expect("compile go");

        assert!(dir.join("answer.wasm").exists());
        let js = fs::read_to_string(dir.join("answer.js")).expect("read js");
        assert!(js.contains("GoProgram"));
        assert!(js.contains("exitCode"));

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn compile_writes_object_pascal_wasm_and_js() {
        let dir = test_dir("objectpascal");
        let source = dir.join("answer.pas");
        fs::write(
            &source,
            "program Answer;\nvar\n  x: Integer;\nbegin\n  x := 40;\n  if x then\n  begin\n    x := x + 2;\n  end;\n  Halt(x);\nend.\n",
        )
        .expect("write source");

        compile_command(vec![
            "delphi".to_owned(),
            source.to_string_lossy().into_owned(),
        ])
        .expect("compile object pascal");

        assert!(dir.join("answer.wasm").exists());
        let js = fs::read_to_string(dir.join("answer.js")).expect("read js");
        assert!(js.contains("ObjectPascalProgram"));
        assert!(js.contains("exitCode"));

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn compile_writes_objective_c_wasm_and_js() {
        let dir = test_dir("objectivec");
        let source = dir.join("answer.m");
        fs::write(
            &source,
            "int run(void) {\n    @autoreleasepool {\n        // Objective-C comments are supported.\n        int value = 40;\n        value = value + 2;\n        return value;\n    }\n}\n",
        )
        .expect("write source");

        compile_command(vec![
            "objc".to_owned(),
            source.to_string_lossy().into_owned(),
        ])
        .expect("compile objective-c");

        assert!(dir.join("answer.wasm").exists());
        let js = fs::read_to_string(dir.join("answer.js")).expect("read js");
        assert!(js.contains("ObjectiveCProgram"));
        assert!(js.contains("exitCode"));

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn compile_writes_rust_wasm_and_js() {
        let dir = test_dir("rust");
        let source = dir.join("answer.rs");
        fs::write(
            &source,
            "pub fn main() -> i32 {\n    // Rust comments and statement if blocks are supported.\n    let mut value: i32 = 40;\n    if value {\n        value = value + 2;\n    }\n    value\n}\n",
        )
        .expect("write source");

        compile_command(vec!["rs".to_owned(), source.to_string_lossy().into_owned()])
            .expect("compile rust");

        assert!(dir.join("answer.wasm").exists());
        let js = fs::read_to_string(dir.join("answer.js")).expect("read js");
        assert!(js.contains("RustProgram"));
        assert!(js.contains("exitCode"));

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn compile_writes_swift_wasm_and_js() {
        let dir = test_dir("swift");
        let source = dir.join("answer.swift");
        fs::write(
            &source,
            "func run() -> Int32 {\n    // Swift comments and statement if blocks are supported.\n    var value: Int32 = 40\n    if value {\n        value = value + 2\n    }\n    value\n}\n",
        )
        .expect("write source");

        compile_command(vec![
            "swift".to_owned(),
            source.to_string_lossy().into_owned(),
        ])
        .expect("compile swift");

        assert!(dir.join("answer.wasm").exists());
        let js = fs::read_to_string(dir.join("answer.js")).expect("read js");
        assert!(js.contains("SwiftProgram"));
        assert!(js.contains("exitCode"));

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
