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

## Documentation

Visit the [official Quix website](https://mhollink.github.io/quix/) for the
Quix Book, language reference, examples and interpreter internals.
The [browser playground](https://mhollink.github.io/quix/playground/) runs
Quix directly in your browser using WebAssembly.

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
interest in using either for arithmetic. You probably should learn how to
type `×` and `÷`.

## The worst of many worlds

| Inspiration        | What Quix borrows                                                     |
|--------------------|-----------------------------------------------------------------------|
| COBOL              | Divisions, verbose declarations and a fixed 72-character line limit   |
| BASIC              | Mandatory, strictly increasing six-digit line numbers                 |
| PHP                | Dollar-prefixed variables and period-based concatenation              |
| C++                | Compulsory semicolons, separate headers and typed pointers            |
| F#                 | Significant indentation and pattern matching                          |
| Mathematics        | Actual multiplication and division symbols                            |
| Bureaucracy        | Mandatory explicit program exit and closing declaration               |
| Chaos              | Case-insensitive variables, case-sensitive keywords and program names |
| Pure inconvenience | Error diagnostics report numbered lines in hexadecimal                |

### Rules, because we need more of them

- Every physical line must start with exactly six decimal digits.
- Line numbers must increase, but do not need to be consecutive.
- No line may be longer than 72 Unicode characters, including the line number.
- Use four indentation spaces per nesting level for executable statements, in addition to the
  compulsory space following the line number.
- Every statement ends in a semicolon. Indentation remains compulsory anyway.
- Use `×` and `÷` for arithmetic, never `*` and `/`.
- Concatenate strings with a period, not a plus sign.
- All source files must finish with a newline.
- Source code is UTF-8. Tabs are strictly forbidden.

If you write a line longer than 72 characters, Quix will not attempt to
understand what you meant. It will simply be disappointed in you.

## Getting started

### Download a precompiled interpreter

Choose your operating system and architecture from the [GitHub releases](https://github.com/mhollink/quix/releases).
Extract the archive (which includes examples and the reference), open a terminal
in that directory, and run:

```sh
./quix --version
./quix run examples/hello.qx
```

On Windows, run `.\quix.exe --version` and `.\quix.exe run examples/hello.qx`
in PowerShell instead. Linux archives use musl for static linking. macOS and
Windows executables are unsigned; obtain them only from the official releases.
Each release contains `SHA256SUMS` for checking archive integrity.

### Build from source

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
It also validates imported module declarations. Runtime errors, including
the use of undeclared variables, are diagnosed when a program is run.

To install the local CLI:

```sh
cargo install --path .
quix --version
quix run examples/hello.qx
```

## Current status: v1.0.0

Quix supports mutable typed variables, three-valued Booleans, nested
conditionals, COBOL-style loops, recursive functions, typed collections,
pattern matching, separately declared modules, typed pointers, inconsistent
parameter passing, exception handling and interactive input/output. The original
programs still work.

```text
000010 IDENTIFICATION DIVISION;
000020 PROGRAM-ID. Indecision;
000030 PROCEDURE DIVISION;
000040     LET $decision : BOOLEAN = PERHAPS;
000050     IF $decision IS EQUAL TO PERHAPS THEN;
000060         DISPLAY "A committee will be appointed.";
000070     OTHERWISE;
000080         DISPLAY "A decision was made.";
000090     END IF;
000100     EXIT PROGRAM WITH 0;
000110 END PROGRAM Indecision;
```

All branches require both increased indentation and an explicit end marker.
Every line still requires its six-digit number. `PERHAPS` is a genuine
Boolean value but cannot itself choose a branch. Compare it explicitly.

Run [FizzBuzz](examples/fizzbuzz.qx) with
`cargo run -- run examples/fizzbuzz.qx`.

### Recursion, with paperwork

Quix insists that every function be declared before it can be defined:

```text
000010 IDENTIFICATION DIVISION;
000020 PROGRAM-ID. Factorial;
000030 DECLARATION DIVISION;
000040   DECLARE FUNCTION factorial(INTEGER) RETURNS INTEGER;
000050 PROCEDURE DIVISION;
000060     DISPLAY factorial(5);
000070     EXIT PROGRAM WITH 0;
000080 FUNCTION factorial($n : INTEGER) RETURNS INTEGER;
000090     IF $n IS EQUAL TO 0 THEN;
000100         RETURN 1;
000110     OTHERWISE;
000120         RETURN $n × factorial($n - 1);
000130     END IF;
000140 END FUNCTION factorial;
000150 END PROGRAM Factorial;
```

Declaration division uses **two** indentation spaces, naturally.
Run `cargo run -- run examples/factorial.qx` for the recursive factorial example.

### Collections with incompatible indexing

```text
000010 IDENTIFICATION DIVISION;
000020 PROGRAM-ID. Collections;
000030 PROCEDURE DIVISION;
000040     LET $items : ARRAY OF INTEGER = [INTEGER: 10, 20, 30];
000050     LET $word : STRING = "Quix";
000060     SET $items[0] TO 99;
000070     DISPLAY $items[0];
000080     DISPLAY $word[1];
000090     DISPLAY LENGTH($items);
000100     EXIT PROGRAM WITH 0;
000110 END PROGRAM Collections;
```

Arrays start at zero. Strings start at one. Both use square brackets.
Naturally, an empty array requires an explicit element type.
Run `cargo run -- run examples/collections.qx`.

### Pattern matching, now with extra endings

```text
000010 IDENTIFICATION DIVISION;
000020 PROGRAM-ID. FizzBuzzMatch;
000030 PROCEDURE DIVISION;
000040     LET $i : INTEGER = 0;
000050     PERFORM VARYING $i FROM 1 BY 1 UNTIL $i > 100;
000060         MATCH $i % 3, $i % 5 WITH;
000070             | 0, 0 => DISPLAY "Fizz" . "Buzz";
000080             | 0, _ => DISPLAY "Fizz";
000090             | _, 0 => DISPLAY "Buzz";
000100             | _, _ => DISPLAY $i;
000110         END MATCH;
000120     END PERFORM;
000130     EXIT PROGRAM WITH 0;
000140 END PROGRAM FizzBuzzMatch;
```

Arms may also introduce scoped bindings and do exact-length array
destructuring. A multi-statement arm starts with `=>;` and adds another
four spaces of indentation for its body. Quix accepts the first matching
arm and refuses to guess if none matches.
Run `cargo run -- run examples/fizzbuzz-match.qx`.

### Header files: extra work by design

A module requires not one, but two additional source files. Both files
start their numbering independently.

**modules.qx**

```text
000010 IDENTIFICATION DIVISION;
000020 PROGRAM-ID. Modules;
000030 INCLUDE "Math.qxh"; // because one file is not enough
000040 PROCEDURE DIVISION;
000050     DISPLAY Math::double(21);
000060     EXIT PROGRAM WITH 0;
000070 END PROGRAM Modules;
```

**Math.qxh**

```text
000010 HEADER-ID. Math;
000020 DECLARATION DIVISION;
000030   DECLARE FUNCTION double(INTEGER) RETURNS INTEGER;
000040 END HEADER Math;
```

**Math.qxm**

```text
000010 MODULE-ID. Math;
000020 FUNCTION double($value : INTEGER) RETURNS INTEGER;
000030     RETURN $value × 2;
000040 END FUNCTION double;
000050 END MODULE Math;
```

Run `cargo run -- run examples/modules.qx` to print `42`.
`check` also loads both files and validates their signatures before any
execution. A module only sees its own functions; the main program calls
them using `Module::function(...)`. Includes resolve relative to the main
source file, and filenames must be simple case-sensitive module names.

Slash-slash comments are now supported outside string literals. Comments
still count toward the line length. A single slash remains invalid arithmetic.

### Pointers, because multiplication was already taken

```text
000010 IDENTIFICATION DIVISION;
000020 PROGRAM-ID. Pointers;
000030 PROCEDURE DIVISION;
000040     LET $number : INTEGER = 21;
000050     LET $p : POINTER TO INTEGER = &$number;
000060     SET *$p TO *$p × 2;
000070     DISPLAY $number;
000080     SET $p TO NULL(INTEGER);
000090     DISPLAY $p;
000100     EXIT PROGRAM WITH 0;
000110 END PROGRAM Pointers;
```

The asterisk finally has a job, and that job is not multiplication.
A pointer can become null or dangling; dereferencing it fails with a
Quix runtime error instead of crashing the Rust interpreter.
Run `cargo run -- run examples/pointers.qx` to print `42` and `NULL`.

### Parameter passing: consistency is overrated

| Parameter type              | Default behavior                                                 |
|-----------------------------|------------------------------------------------------------------|
| INTEGER, BOOLEAN, EXCEPTION | By value                                                         |
| STRING                      | Alias the caller's variable; expressions use a private temporary |
| ARRAY OF type               | By value (legacy compatibility, unless explicitly BY REF)        |
| POINTER TO type             | By value (the pointer is copied, not its target)                 |

Use `BY VALUE` or `BY REFERENCE` (`BY REF` when 72 columns demand
some mercy) to override the default. The mode is part of the forward
declaration. See [parameters.qx](examples/parameters.qx) for a program
where mutating each argument has deliberately different consequences.

### Exception handling: please complete the incident report

```text
000010 IDENTIFICATION DIVISION;
000020 PROGRAM-ID. Paperwork;
000030 PROCEDURE DIVISION;
000040     ATTEMPT;
000050         DISPLAY 1 ÷ 0;
000060     CATCH RUNTIME INTO $fault;
000070         DISPLAY PHASE($fault) . ": " . MESSAGE($fault);
000080     CATCH EXCEPTION INTO $fault;
000090         DISPLAY MESSAGE($fault);
000100     FINALLY;
000110         DISPLAY "Paperwork complete.";
000120     END ATTEMPT;
000130     EXIT PROGRAM WITH 0;
000140 END PROGRAM Paperwork;
```

Output:

```text
RUNTIME: division by zero
Paperwork complete.
```

An `ATTEMPT` must have at least one classified `CATCH` and an explicit
`FINALLY`, even if the cleanup block is empty. Catch `RUNTIME` errors
(the interpreter's own complaints), `EXCEPTION` errors (deliberately
thrown complaints), or `ANY` of the two. The first matching handler wins.

`THROW EXCEPTION WITH "A form is missing";` creates a user exception.
A caught diagnostic is a typed `EXCEPTION` value: inspect it using
`MESSAGE`, `PHASE` or `DIAGNOSTIC`, or throw it again to retain the
original phase and hexadecimal line label. Cleanup runs even when a
function returns or an exception escapes. In the finest tradition of
inconvenience, a return or error in FINALLY replaces the pending outcome.

Run `cargo run -- run examples/exceptions.qx`.

### Terminal I/O: request a value in writing

```text
000010 IDENTIFICATION DIVISION;
000020 PROGRAM-ID. Greeting;
000030 PROCEDURE DIVISION;
000040     LET $name : STRING = "";
000050     DISPLAY "What is your name?";
000060     ACCEPT INPUT INTO $name;
000070     DISPLAY "Hello, " . $name . "!";
000080     EXIT PROGRAM WITH 0;
000090 END PROGRAM Greeting;
```

The variable must already exist and have a supported type. Quix will not
guess what you meant by the input.

| Destination               | Accepted input                                         |
|---------------------------|--------------------------------------------------------|
| STRING                    | Any UTF-8 line, including an empty line                |
| INTEGER                   | A signed 64-bit decimal integer; no surrounding spaces |
| BOOLEAN                   | Exactly YES, NO or PERHAPS                             |
| ARRAY, POINTER, EXCEPTION | Not accepted                                           |

DISPLAY writes and flushes its output immediately. ACCEPT reads one line
from standard input, including redirected or piped input. Wrong input or
end of input raises a catchable RUNTIME error instead of silently retrying
or changing the existing value.

```sh
cargo run -- run examples/input.qx
printf 'Marcel\n' | cargo run -- run examples/input.qx
```

For an interactive form that combines all three supported types, pattern
matching and exception handling, try:

```sh
cargo run -- run examples/permit.qx
```

The CLI keeps output already displayed if the program later fails.
Library callers can provide independent readers and writers for tests,
scripts and embedding without using a real terminal.

### Quix in the browser

The WebAssembly adapter compiles the existing Rust interpreter for browsers.
There is no second implementation of the language, and the native CLI
continues to work as before. See [wasm/README.md](wasm/README.md) for build
instructions, module loading and the typed JavaScript API.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-pack --locked
wasm-pack build wasm --target web --release --out-name quix_wasm
```

This builds the WebAssembly package in wasm/pkg/. It exposes check,
execute and version, used by the browser playground.
Input is supplied before execution. The CLI and playground use the same
intentionally terse diagnostic, such as `Error at 0x32: expected an integer`.
The underlying API retains the original phase, source file and physical line.

See [SPEC.md](SPEC.md) for precise behavior and [ARCHITECTURE.md](ARCHITECTURE.md)
for a walkthrough of the Rust internals.

### Future sources of suffering

- [x] COBOL-style verbose loop syntax.
- [x] A third Boolean value: `PERHAPS`.
- [x] Declaration division and forward function declarations.
- [x] Zero-based arrays, one-based string indexing.
- [x] F#-style pattern matching with `END MATCH`.
- [x] Separate header files and modules.
- [x] Slash-based `//` comments (not division).
- [x] Typed pointers using the reserved `*` character.
- [x] Deliberately inconsistent parameter passing.
- [x] Exception handling and additional paperwork.
- [x] Interactive terminal input and immediate output.
- [ ] Unused variables become compilation errors only on Fridays.

These are deliberately ridiculous design proposals where not yet implemented.

## Development

The native interpreter and CLI use only the Rust standard library.
The separate WebAssembly crate adds host-specific bindings.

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
  environment.rs   Lexical scope frames and typed bindings
  memory.rs        Shared slots and non-owning typed pointers
  value.rs         Runtime values and type rules
  streams.rs       Typed input and flushed output using Rust I/O traits
  linker.rs        Header and module resolution
  error.rs         Structured diagnostic errors
tests/             Language and CLI regression tests
examples/          Example Quix programs
wasm/              Browser bindings, tests and build instructions
website/           Astro + Starlight documentation website
```

Pipeline:

```text
Source → Layout validation → Lexer → Parser / AST → Linker → Interpreter
```

Keep the language core independent from the CLI and WebAssembly adapter.
This makes its behavior straightforward to test without spawning external processes.

Run `cargo fmt` and `cargo test` before contributing. For optional additional
static analysis, use `cargo clippy --all-targets`. 

The WebAssembly crate has independent tests;
see [wasm/README.md](wasm/README.md).

The documentation website can be developed independently of Rust. See
[website/README.md](website/README.md) for local development and deployment.

## Releases

The release workflow validates the tag and both Cargo package versions,
then tests and builds each native target, packages the files and creates a
GitHub release only after all assets have been verified. See
[RELEASING.md](RELEASING.md) for the applicable paperwork.

## License

A license has not yet been selected.
