# Language Selection

The long-term goal is to grow toward ten popular languages that are commonly
compiled to binary output. The current priority order uses the June 2026 TIOBE
index as the popularity signal, then filters out languages that are primarily
VM-first, interpreted, query, shell, or markup languages.

This is a pragmatic project order, not a claim that popularity equals language
quality. The browser compiler model also matters: each language must support a
single source string and must compile without filesystem access, project graphs,
package managers, or external link steps.

## Current Order

1. C
2. C++
3. Delphi/Object Pascal
4. Rust
5. Go
6. Swift
7. Ada
8. Fortran
9. Assembly
10. Objective-C

## Implemented So Far

- Brainfuck: existing bootstrap compiler and byte-oriented wasm runtime.
- Tiny BASIC: existing bootstrap compiler for simple line-numbered programs.
- C: first popular compiled language slice, now in its third feature pass. The
  current subset accepts `int main()` or `int main(void)` with local `int`
  declarations that have initializers, simple assignments, identifier
  references, braced `if`/`else` statements, one final `return` expression,
  C comments, decimal `i32` literals, parentheses, unary `+`/`-`, and `+ - * /`.
- C++: second popular compiled language slice, now in its third feature pass.
  The current subset accepts the same C-compatible local declaration,
  assignment, identifier expression, braced `if`/`else`, final return, and
  arithmetic shape as C, adds `auto` local declarations inferred as i32 values,
  C++ line/block comments, and deliberately avoids namespaces, classes,
  templates, overloads, references, exceptions, and the standard library.
- Delphi/Object Pascal: third popular compiled language slice, now in its
  third feature pass. The current subset accepts an optional `program Name;`,
  optional `var` declarations for integer variables, `:=` assignments, block
  `if`/`then`/`else` statements, one final `Halt(expr)` or `Exit(expr)`
  statement, identifier expressions, i32 arithmetic, Pascal `div`, and Pascal
  comment forms.
- Rust: fourth popular compiled language slice, now in its third feature pass.
  The current subset accepts a single `fn main() -> i32` or `fn run() -> i32`
  item, initialized `let` bindings with optional `mut` and optional `: i32`,
  assignment to mutable locals, statement-level `if`/`else` blocks, identifier
  expressions, a final tail expression or `return expr;`, comments, and i32
  arithmetic.
- Go: fifth popular compiled language slice, now in its third feature pass.
  The current subset accepts `package main`, one `func main() int` or
  `func run() int`, initialized `var name int = expr` declarations, short
  `name := expr` declarations, assignment to existing locals, statement-level
  `if`/`else` blocks, identifier expressions, one final `return expr`,
  comments, and i32 arithmetic.
- Swift: sixth popular compiled language slice, now in its third feature
  pass. The current subset accepts one `func main() -> Int32` or
  `func run() -> Int32`, initialized `let` and `var` locals with optional
  `: Int32`, assignment to `var` locals, statement-level `if`/`else` blocks,
  identifier expressions, a final tail expression or `return expr`, comments,
  and i32 arithmetic.
- Ada: seventh popular compiled language slice, now in its second feature pass.
  The current subset accepts one `function Main return Integer is ... end Main;`
  or `Run` equivalent, initialized `Integer` declarations before `begin`,
  assignment statements before one final `return expr;`, identifier
  expressions, Ada `--` comments, and i32 arithmetic.
- Fortran: eighth popular compiled language slice, now in its second feature
  pass. The current subset accepts one free-form `program main` with optional
  `implicit none`, initialized `integer :: name = expr` declarations,
  assignment statements before one final `stop expr`, identifier expressions,
  optional `end` forms, Fortran `!` comments, and i32 arithmetic.
- Assembly: ninth popular compiled language slice, now in its second feature
  pass. The current subset accepts a tiny x86-64/Intel-shaped `main:` or
  `run:` block with EAX/EBX moves, immediate or register arithmetic, comments,
  and `ret`.
- Objective-C: tenth popular compiled language slice, now in its second feature
  pass. The current subset accepts one Foundation-free `int main(void)` or
  `int run(void)` with initialized `int` locals, assignment statements before
  one final `return expr;`, identifier expressions, optional
  `@autoreleasepool`, C-family comments, and i32 arithmetic.

## Why C First

C is the highest-ranked language in the filtered compiled-to-binary set and it
fits this repository's one-file browser compiler constraint better than the
larger runtime and toolchain requirements of C++, Rust, Go, Swift, Ada, or
Fortran. A useful C subset can grow incrementally from expressions to locals,
control flow, functions, pointers, and then limited library support.

## Why C++ Second

C++ is the second-highest language in the filtered compiled-to-binary order. It
shares enough syntax with C that a tiny one-file `int main` subset can reuse the
same WebAssembly runtime contract while establishing a separate C++ compiler
surface. The first pass is intentionally conservative; the second pass adds the
C-compatible declaration and statement surface, and the third pass adds a narrow
C++-specific `auto` local declaration before moving into broader C++ constructs.

## Why Delphi/Object Pascal Third

Delphi/Object Pascal is the third language in the filtered compiled-to-binary
order. Delphi is a native-code toolchain family and Object Pascal has a compact
program shape that fits this repository's one-file compiler model for a first
slice. The initial implementation uses `Halt(expr)` or `Exit(expr)` as a
process-style return value while leaving units, declarations, routines, classes,
and RTL support for later passes. The third pass adds block conditionals before
broader Pascal statement forms or comparison operators.

## Why Rust Fourth

Rust is the fourth language in the filtered compiled-to-binary order and is a
native-code systems language with strong current adoption. A first browser
compiler slice can avoid Cargo, crates, ownership, borrowing, and standard
library concerns by accepting one integer-returning function and compiling it to
the repository's existing `run() -> i32` wasm runtime contract. The second pass
adds straight-line `let` bindings and mutable assignment, and the third pass
adds statement-level `if` blocks before approaching Rust expression-if,
ownership, borrowing, or trait semantics.

## Why Go Fifth

Go is the fifth language in the filtered compiled-to-binary order and still
fits the repository's browser compiler constraint once imports, modules,
packages beyond `main`, and runtime services are set aside. A first slice can
treat Go as one `package main` file with one integer-returning function and
reuse the existing `run() -> i32` wasm contract. The second pass adds
straight-line local declarations and assignments, and the third pass adds
statement-level `if` blocks while postponing broader control flow, imports,
calls, and the standard library.

## Why Swift Sixth

Swift is the sixth language in the filtered compiled-to-binary order and is a
native-code language used across Apple platforms and server-side Swift. A first
browser compiler slice can avoid SwiftPM, modules, imports, Foundation, the
standard library, ARC, ABI details, and runtime services by accepting one
integer-returning function and compiling it to the repository's existing
`run() -> i32` wasm contract. The second pass adds straight-line local bindings
and mutable assignment, and the third pass adds statement-level `if` blocks
before approaching Swift `Bool` conditions, type-system, or runtime behavior.

## Why Ada Seventh

Ada is the seventh language in the filtered compiled-to-binary order and is a
native-code systems language with long-lived use in safety-critical and
embedded domains. A first browser compiler slice can avoid context clauses,
packages, project files, elaboration rules, and runtime library dependencies by
accepting one Integer-returning function body and compiling it to the existing
`run() -> i32` wasm contract. The second pass adds initialized local Integer
declarations and simple assignments before approaching broader Ada unit and
type-system behavior.

## Why Fortran Eighth

Fortran is the eighth language in the filtered compiled-to-binary order and
remains relevant in scientific and numerical computing. A first browser
compiler slice can avoid modules, intrinsics, arrays, I/O, and runtime-library
dependencies by accepting one free-form `program main` and compiling it to the
existing `run() -> i32` wasm contract. The second pass adds optional
`implicit none`, initialized scalar Integer declarations, simple assignment
statements, and identifier expressions before approaching broader Fortran
program-unit and type semantics.

## Why Assembly Ninth

Assembly is the ninth language in the filtered compiled-to-binary order. It is
not one language in the same sense as C or Fortran, so the first slice uses a
small x86-64/Intel-shaped source surface that fits the repository's browser
compiler model: one source string, one entry label, and EAX compiled to the
existing `run() -> i32` wasm contract. The second pass adds EBX, register moves,
and register-source arithmetic before later passes add sections, memory
operands, labels, jumps, and ABI shapes before approaching object-file or
machine-code assembly behavior.

## Why Objective-C Tenth

Objective-C is the tenth language in the filtered compiled-to-binary order. It
is a native-code C-family language, but practical Objective-C usually requires
Clang-compatible preprocessing, headers, object files, an Objective-C runtime,
selectors, classes, and Foundation or platform frameworks. A first browser
compiler slice can still fit this repository's one-source-file model by
accepting a Foundation-free integer entry function, preserving a small
Objective-C syntax marker with optional `@autoreleasepool`, and compiling to
the existing `run() -> i32` wasm contract. The second pass adds initialized
scalar `int` locals, simple assignments, and identifier expressions before
approaching `@interface`, message sends, classes, ARC, or runtime behavior.

## Upstream Tests

Only permissively licensed upstream tests should be downloaded dynamically by
CI. Do not commit upstream test files to this repository.

The current upstream C smoke source is `rui314/chibicc` at commit
`90d1f7f199cc55b13c7fdb5839d1409806633fdb`, which is MIT licensed. The workflow
downloads the license and arithmetic test source at runtime, checks the expected
license marker, uses a temporary directory outside the repository, extracts only
simple return-expression assertions that match the implemented C subset, and
compiles them locally.

The C smoke script also downloads `chibicc` `test/control.c` from the same MIT
pin, checks `if`/`else` markers, and compiles generated block-form C smoke
programs that mirror compatible conditional assignment behavior. It also
downloads `nlsandler/writing-a-c-compiler-tests` at
commit `ae12014d2dec14488f3f80d14df4b6d8e4634d7d`, verifies its MIT license,
checks local-variable and comment markers from chapter 5 tests, and compiles
generated local straight-line C programs that mirror compatible declaration,
assignment, identifier, and comment behavior from those sources.

The C++ smoke script uses the same MIT-licensed chibicc arithmetic source as
C-compatible C++ programs, checks MIT-licensed local-variable markers from
`TheAlgorithms/C-Plus-Plus` at commit
`b9c118fb5dca86f6325e816481959e1e6c360373`, and also checks MIT-licensed
nlsandler local-variable markers before compiling generated local C++
declaration/comment/if/auto programs. This validates the C-compatible
arithmetic, local-variable, branch, C++ `auto` local, and return-value runtime
for the current C++ slice; it is not a C++ conformance suite. Broader
C++-specific upstream suites, including
LLVM/Clang tests under Apache-2.0 WITH LLVM-exception, require feature
filtering before they are useful for this minimal subset.

The Delphi/Object Pascal smoke script downloads `enif77/SharpPascal` at commit
`6761d1aabe65dbfbca8aecf6e9cf3ae53e64effe`, verifies its MIT license, and
downloads a tiny upstream Pascal resource program. SharpPascal's resource
programs are broader than the current Object Pascal slice, so the script uses
that upstream source as a license/source availability check and runs local
`var`/assignment/block-if/`Halt(expr)` programs in a temporary directory for
executable validation.

The Rust smoke script downloads `rust-lang/rust` at commit
`c55fad5a9048ad0f7cff2a4867a297647af9392b`, verifies its MIT/Apache-2.0 license
files, downloads an upstream arithmetic UI test, extracts only simple
`assert_eq!` division cases, checks Clippy UI-test markers for `let`, mutable
assignment, explicit `return`, and `if`/`else`, and compiles generated local
`fn main() -> i32` programs from a temporary directory outside the repository.

The Go smoke script downloads `golang/go` at commit
`6d1bcd100967062e45b4f0df2daebcf6df7a02d4`, verifies its BSD-style license,
downloads `test/ken/divconst.go`, extracts constant divisors from the upstream
integer-division test, checks upstream variable, short declaration, assignment,
return, arithmetic, and `if`/`else` markers, and compiles generated local
`package main` programs that exercise compatible divisor, local-variable, and
conditional cases.

The Swift smoke script downloads `swiftlang/swift` at commit
`5b92e5c57d0058648761c5de01b7174f00337831`, verifies its Apache-2.0 license,
downloads `test/Interpreter/binary_operator_perf.swift`, checks expected
operator-test markers plus Swift `let`/`var`/assignment/return and `if`/`else`
markers, and compiles local `func main() -> Int32` smoke programs that mirror
compatible arithmetic, local-variable, and conditional cases from those
sources.

The Ada smoke script downloads the `intro-to-ada/Increment` example subtree from
`michelou/ada-examples` at commit
`44ae9e67d60d1eaaffda2b04a87888a781df8857`, verifies the MIT license marker in
that subtree's Makefile, checks that the Makefile builds the same source
subtree, downloads the `Show_Increment` main plus `Increment_By` spec/body
source files, checks compatible declaration, assignment, and `return I + Incr;`
source markers, and compiles generated local `function Main return Integer`
smoke programs that mirror compatible return arithmetic and local-variable
cases. Broader Ada conformance sources such
as ACATS are useful future research targets but are too harness-heavy for this
minimal subset.

The Fortran smoke script downloads `lfortran/lfortran` at commit
`9313a2926958dc8814e892f491a9dc49fe1192a6`, verifies its BSD-3 license markers,
downloads an upstream `tests/stop.f90` source with the compatible `(2+3)*5`
constant expression, checks `tests/global_scope7.f90` markers for
`integer :: x = 6`, `x = x + 1`, and `2*x`, and compiles generated local
`program main` smoke programs that mirror compatible arithmetic and
local-variable cases from those sources.

The Assembly smoke script downloads `santi224m/learn-nasm` at commit
`a3dedc7badfd6484ebce81949ab6f7c20b82072b`, verifies its MIT license markers,
downloads the upstream README, checks `mov eax, ebx`, `add eax, ebx`,
`sub eax, ebx`, `imul rdx, rax`, and `mov rax, 1` markers, and compiles
generated local Intel-shaped `main:` smoke programs that fit the EAX/EBX
Assembly subset. The upstream examples use Linux `_start`, memory operands,
extra registers, and syscall exits, so they are used as license/source markers
rather than compiled directly.

The Objective-C smoke script downloads `Kitware/CMake` at commit
`258f92379f51f34449c40e870ab64eb68f60248d`, verifies its BSD-style license
marker, downloads a tiny `.m` Objective-C mode fixture, checks `__OBJC__`,
`int main()`, and `return 0;` markers, then downloads Apache-2.0 `erikdoe/ocmock`
at commit `7f6e9e9b6c9ffa19a9040860da9f7a1f202b9f4d` and checks
Objective-C local declaration, assignment, and `@autoreleasepool` markers. It
compiles generated local Foundation-free `int main`/`int run` smoke programs
with local variables and assignments that mirror those source shapes while
staying inside the Objective-C subset.

Future C passes can also evaluate `nlsandler/writing-a-c-compiler-tests`, which
is MIT licensed and staged for incremental C compiler development. Broader
suites such as `c-testsuite` or LLVM's test suite need per-test license and
feature filtering before use.
