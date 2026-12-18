# Quix

> Because programming wasn't difficult enough.

Quix (pronounced **kwiks**) is an esoteric programming language for people who
believe writing "Hello World" should involve considerably more administration.

Inspired by languages such as Brainfuck and Whitespace, Quix takes some of the
most inconvenient ideas from decades of programming language design, combines
them, and asks: what if we made these mandatory?

It has a strict line length, compulsory line numbers, actual mathematical
symbols, excessive ceremony and just enough modern ideas to make everything
worse.

Quix is a hobby project. It is not intended for production, enterprise use,
or anyone with a deadline.

## Hello World

```text
000010 IDENTIFICATION DIVISION;
000020 PROGRAM-ID. HelloWorld;
000030
000040 PROCEDURE DIVISION;
000050     DISPLAY "Hello" . " World!";
000060     EXIT PROGRAM WITH 0;
000070 END PROGRAM HelloWorld;
```

Output:

```text
Hello World!
```

Seven numbered lines. One message. A triumph of bureaucracy.

## Elementary arithmetic

```text
000010 IDENTIFICATION DIVISION;
000020 PROGRAM-ID. Arithmetic;
000030
000040 PROCEDURE DIVISION;
000050     LET $Number : INTEGER = 12;
000060     LET $result : INTEGER = ($NUMBER × 4) ÷ 2;
000070     DISPLAY "The result is: " . $result;
000080     EXIT PROGRAM WITH 0;
000090 END PROGRAM Arithmetic;
```

Output:

```text
The result is: 24
```

Your keyboard may provide a perfectly good asterisk and slash. Quix has no
interest in either. You probably should learn how to type `×` and `÷`.

## The worst of many worlds

| Inspiration        | What Quix borrows                                                     | 
|--------------------|-----------------------------------------------------------------------|
| COBOL              | Divisions, verbose declarations and a fixed 72-character line limit   | 
| BASIC              | Mandatory, strictly increasing six-digit line numbers                 | 
| PHP                | Dollar-prefixed variables and period-based concatenation              | 
| C++                | Compulsory semicolons, plus future headers and pointers               | 
| F#                 | Significant indentation, plus future pattern matching                 | 
| Mathematics        | Actual multiplication and division symbols                            | 
| Bureaucracy        | Mandatory explicit program exit and closing declaration               | 
| Chaos              | Case-insensitive variables, case-sensitive keywords and program names | 
| Pure inconvenience | Error diagnostics report numbered lines in hexadecimal                | 

### Rules, because we need more of them

- Every physical line must start with exactly six decimal digits.
- Line numbers must increase, but do not need to be consecutive.
- No line may be longer than 72 Unicode characters, including the line number.
- Use four indentation spaces for executable statements, in addition to the
  compulsory space following the line number.
- Every statement ends in a semicolon. Indentation remains compulsory anyway.
- Use `×` and `÷` for arithmetic, never `*` and `/`.
- Concatenate strings with a period, not a plus sign.
- All source files must finish with a newline.
- Source code is UTF-8. Tabs are strictly forbidden.

If you write a line longer than 72 characters, Quix will not attempt to
understand what you meant. It will simply be disappointed in you.

## Getting started

Install stable Rust and Cargo via [rustup](https://rust-lang.org/install/).
On Ubuntu, you also need a system linker, supplied by `build-essential`.

```sh
sudo apt install build-essential curl
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"
```

Verify your installation:

```sh
rustc --version
cargo --version
```

In this repository:

```sh
cargo build
cargo test
cargo run -- run examples/hello.qx
cargo run -- run examples/arithmetic.qx
cargo run -- check examples/hello.qx
```

`check` validates the source layout and syntax without executing the program.
Runtime errors, including the use of undeclared variables, are diagnosed when
a program is run.

To install the local CLI:

```sh
cargo install --path .
quix --version
quix run examples/hello.qx
```

## Current status: v0.1.0 starter

The initial milestone implements a dependency-free, tree-walking interpreter.
It supports integer and string values, immutable typed variable declarations,
arithmetic, parentheses, string concatenation, display statements and explicit
program exit.

It is not a complete language yet. In particular, conditional branches, loops,
functions, mutation, files, pointers, pattern matching and forward declarations
are intentionally absent from the current grammar.

See [SPEC.md](SPEC.md) for precise language behavior rather than guessing what
the interpreter will accept.

### Future sources of suffering

- [ ] COBOL-style `DECLARATION DIVISION` and verbose loop syntax.
- [ ] F#-style pattern matching, terminated by semicolons and `END MATCH`.
- [ ] Forward function declarations and separate header files.
- [ ] A third Boolean value: `PERHAPS`.
- [ ] Zero-based arrays, one-based string indexing.
- [ ] Reserve `*` for pointers and `/` for comments.
- [ ] Unused variables become compilation errors only on Fridays.

These are deliberately ridiculous design proposals, not implemented promises.

## Development

The implementation uses only the Rust standard library.

```text
src/
  main.rs          Command-line entry point
  lib.rs           Public check and run functions
  source.rs        Numbering, line length and physical layout
  token.rs         Lexical token definitions
  lexer.rs         Text to tokens
  ast.rs           Abstract syntax tree
  parser.rs        Source structure and expression parsing
  interpreter.rs   Expression and statement evaluation
  error.rs         Structured diagnostic errors
tests/             Language and CLI regression tests
examples/          Example Quix programs
```

Pipeline:

```text
Source → Layout validation → Lexer → Parser / AST → Interpreter
```

Keep the language core independent from the CLI. This makes its behavior
straightforward to test without spawning external processes.

Run `cargo fmt` and `cargo test` before contributing. For optional additional
static analysis, use `cargo clippy --all-targets`.

## License

A license has not yet been selected.