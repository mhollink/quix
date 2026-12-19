# How Quix works (and why)

Quix is intentionally inconvenient for its users. The implementation is not
intended to be inconvenient for its maintainers. It uses standard-library Rust
and a tree-walking interpreter rather than generating native machine code.

## From text to output

```text
                  main.rs (CLI)
                       |
                 lib.rs (public API)
                       |
       source.rs -> lexer.rs -> parser.rs
                                    |
                                  AST
                                    |
                   loader -> linker.rs
                                    |
                             interpreter.rs
                              /           \
                       environment.rs   value.rs
                                    |
                                 streams.rs
                                /          \
                           BufRead         Write
```

The program passes through a series of smaller transformations. Each component
has its own responsibility and can report a structured error. In particular,
the CLI is not the interpreter: library callers can run in-memory source
without opening a file or printing anything.

### Physical source: source.rs

A Quix line has a numbered prefix, a maximum width and a required separator.
The source reader checks these rules before parsing the grammar. This means
that a line longer than 72 Unicode scalar values fails even if the excess is
inside a comment. A second step strips comments outside quoted strings.

`SourceLine<'a>` borrows a slice of the input. The lifetime parameter tells
Rust that the slices cannot outlive their source string. This avoids
allocating a second string for every physical line. A Location tracks both
the physical line index and the deliberately inconvenient numbered label.

### Lexical analysis: lexer.rs and token.rs

The lexer translates characters into tokens, e.g.:

```text
LET $total : INTEGER = 4 × 3;
Word("LET"), Variable("TOTAL"), Colon, Word("INTEGER"),
Equals, Integer(4), Multiply, Integer(3), Semicolon
```

It uses a peekable Unicode character iterator. Lookahead handles such
two-character tokens as `==`, `=>` and `::`. Converting variable names to
uppercase here avoids repeated normalization in all subsequent scopes.

### Syntax: parser.rs and ast.rs

The program parser enforces divisions, declarations and indentation. It
delegates each line to a token parser. Recursive blocks correspond to the
nested blocks of the resulting abstract syntax tree (AST). A block parser
returns when it sees a dedent; its parent must still consume the correct
closing marker.

Expressions use precedence climbing: every operator has a binding strength,
and the recursive parser only consumes operators at or above the current
threshold. Raising the threshold for the right operand implements
left-associative binary operators. Indexing is handled immediately after
the primary expression because it binds tighter than arithmetic.

Rust enums represent the allowed forms of expressions, statements, patterns
and values. An exhaustive match is a compiler-checked reminder when adding
another language feature. Recursive nodes such as Binary use Box: it
allocates their children separately so an Expr itself has a known size.
The AST owns literal strings and identifiers, unlike borrowed SourceLines,
so the original input can be dropped after parsing.

### Linking: linker.rs

Includes are not executed. The linker resolves a validated module name to a
header and module body, validates prototypes and definitions, then inserts
functions under qualified names. The source loader is a closure supplied by
the caller; it is deliberately not hidden filesystem access. A CLI loader
uses the main file's directory, while a test loader can use literal strings.

A BTreeMap is used for signatures and function definitions to keep ordering
and missing-definition diagnostics deterministic. Variable frames use
HashMap because they require quick lookup by name rather than sorted order.

### Evaluation: interpreter.rs and value.rs

An expression describes how to compute something. Value is what it computes.
For example, the expression multiplication of 4 and 3 returns
Value::Integer(12). Operations use checked arithmetic: ordinary integer
operations in Rust can behave differently in debug and release builds when
they overflow, and Quix should not inherit that inconsistency.

A scope is a stack frame in Environment. Declaring a variable modifies the
current frame; reading or assigning searches from the most nested frame
outward. Entering a block pushes a frame and leaving it pops that frame, even
on errors. This means a loop body can declare a new local on every iteration.

Function calls temporarily replace the environment with an isolated invocation
frame and bind typed arguments according to their passing mode. They restore the caller's environment
and namespace before propagating a result or error. This explicit separation
makes recursion possible without sharing local state. A depth limit protects
the Rust call stack.

### Storage and pointers: memory.rs

In v0.7 Environment maps names to Slot handles rather than storing Value
directly. A Slot wraps Rc<RefCell<Binding>>. Rc is a single-threaded
reference-counted owner, and RefCell permits controlled mutation through a
shared owner. Cloning the slot aliases storage, whereas reading the slot
clones its current Value. The declared type remains in the Binding and
every write checks it.

A Quix pointer stores Weak<RefCell<Binding>> (or None for typed null) rather
than an owning Rc. Weak does not keep the referent alive; upgrade yields a
temporary owner or returns None. This models dangling pointers without
unsafe Rust or unmanaged memory. Retaining weak identity lets pointers
compare by referent rather than by their current values.

The interpreter separates lvalues (places designating storage) from rvalues
(computed values). resolve_place obtains a Slot from a variable or
dereference. evaluate reads a Value, while SET resolves a slot before
evaluating the right-hand expression. The interpreter never holds an
active RefCell borrow while evaluating arbitrary Quix expressions or
calling another function; this prevents re-entrant borrow conflicts.

Parameter passing establishes either a new slot (BY VALUE) or an additional
owning handle to an existing one (BY REF). For STRING, the implicit mode
aliases addressable arguments and creates a temporary for other expressions.
The function frame is still isolated; only the explicitly shared storage
is accessible. Ordinary arrays copy values; arrays of pointers copy the
pointers but do not clone their pointees.

Pattern matching stages candidate bindings in a temporary list. It introduces
them into a fresh scope only after every pattern in the arm has matched.

### Control flow and error handling

The interpreter's Flow enum represents ordinary continuation, a function
RETURN or a program EXIT. Result is a separate concern: Err represents a
language error. The question mark operator propagates errors automatically,
but scopes and calls deliberately capture the result and restore their frame
before returning it. A question mark used too early would skip that cleanup.

In v0.8 ATTEMPT deliberately captures the result of its scoped block instead
of immediately using the question mark operator. The interpreter examines
an Err to select a handler and wraps the same structured Error in
Value::Exception, rather than inventing a second diagnostic type. It records
the original module or entry point before handing the value to Quix code.
A rethrow can simply return that Error untouched, even after the value has
crossed a function boundary.

Both successful and failing attempts produce a pending Result<Flow, Error>.
The interpreter evaluates FINALLY in another scope and resolves the two
outcomes: normal continuation preserves the pending result; an error or
return in FINALLY replaces it. This explicitly models the intentionally
awkward return/throw precedence without host panics or language-level
unwinding machinery. The catch and cleanup scopes are popped on every
path, just like ordinary blocks, so weak pointers to their locals expire
normally. Handler selection is not repeated for errors in a catch or cleanup.

### Input and output: streams.rs

Prior to v0.9, the interpreter collected output in a String and the CLI
printed it only when execution finished. That does not work for interactive
programs: a prompt must be visible while the interpreter is waiting for
input.

The Streams struct borrows a BufRead and a Write for the duration of a run.
These are standard-library traits: an interface for reading buffered input
and an interface for writing bytes. A reference to a trait object
(&mut dyn BufRead or &mut dyn Write) permits different concrete implementations
without making the interpreter generic over every possible device. Borrowing
rather than owning the streams lets the caller inspect or reuse them
after execution.

DISPLAY uses formatted writing followed by flush. Flushing tells a buffered
writer to make its data available immediately. ACCEPT reads one logical
line and distinguishes zero bytes (end of input) from a newline-only
record (an empty string). It removes only the line terminator. Typed
conversion happens before assignment: failed conversion raises a structured
Runtime error, but cannot overwrite the destination. The interpreter resolves
the existing Slot first, so an unsupported or undeclared variable never
consumes the next line, and an aliased parameter updates the same storage
as SET.

The CLI locks stdin and stdout once for the duration of the program.
Functions share those streams even when the variable environment is swapped
out. No terminal-specific calls are hidden in the language core. Host I/O
errors are translated into the same Error structure used for arithmetic
failures, so ATTEMPT can handle them and FINALLY still runs.

The public run_with_io and run_with_loader_and_io functions return an exit
code, writing incrementally to the caller's writer. The legacy run and
run_with_loader convenience functions instead inject empty input and a byte
vector and return the original Execution structure on success. This keeps
old tests and API callers working; interactive tests use Cursor and Vec.

An uncaught error no longer erases output already sent to the CLI.
Likewise, exception handling cannot undo input that was consumed.
The buffered convenience functions still discard their private output when
returning an error. Syntax and linking happen before either stream is used.
The CLI tests wait for a prompt before sending input, protecting against
regressions where a buffered prompt and a blocked read deadlock the program.

### WebAssembly: wasm/

The native language core deliberately knows nothing about WebAssembly or
JavaScript. The wasm crate depends on the root library through a Cargo
path dependency. Building this crate for wasm32-unknown-unknown compiles
the existing Rust implementation for the browser instead of duplicating
the parser or interpreter.

The adapter is split into two layers. adapter.rs contains ordinary Rust:
it provides a case-sensitive map of virtual module files, injects a Cursor
and a Vec into the existing stream API, and translates Execution/Error
into serializable result structures. The compiler checks that the mapping
of native error phases is exhaustive. Keeping this layer independent of
JavaScript enables normal Rust unit tests.

lib.rs in the wasm crate is the JavaScript boundary. wasm-bindgen exports
check, execute and version, and serde-wasm-bindgen constructs plain objects
from the serializable Rust structures. Null is used explicitly for absent
fields, and custom TypeScript declarations describe the success/error
result variants. This makes it possible for an editor to select source
files and physical lines without parsing diagnostic messages. The core
`fmt::Display` implementation in error.rs is the single source of the
human-readable diagnostic: it intentionally omits the phase, physical line
and originating file. The CLI, DIAGNOSTIC and the adapter's formatted field
all use it. The browser simply renders that field instead of reconstructing
it. Language errors are returned as data, while invalid host arguments and
binding errors are JavaScript exceptions.

The adapter has its own Cargo manifest and lockfile, so binding dependencies
do not enter the native CLI's dependency graph. wasm-pack generates the web
package, including the JS glue, TypeScript definitions and .wasm binary.
CI tests the adapter on the native target and loads the compiled web package
in Node.js to verify that the generated bindings agree with the documented
contract.

WebAssembly exports are synchronous: input must be prepared before running,
and output is available after completion. The browser playground runs
these exports inside a fresh Web Worker per request and offers cancellation
by terminating the worker. A ten-second deadline also terminates an execution
that fails to finish. This preserves the language's unbounded execution model while
keeping the user interface responsive.

### Testing and extending the language

- `cargo test` runs syntax, runtime, regression and CLI tests.
- `cargo run -- check examples/hello.qx` validates without interpreting.
- `cargo run -- run examples/hello.qx` interprets a program.
- `cargo fmt` applies standard Rust code formatting.
- `cargo clippy --all-targets` provides additional linting.

For a new syntax feature, start with a small numbered example and write tests
for valid syntax, invalid syntax, normal execution, and runtime failures.
Then extend the token/AST/parser/runtime components that actually need the
change. Update SPEC.md to specify the behavior and README.md to demonstrate it.

Quix uses a simple tree-walk rather than bytecode or an LLVM backend.
That keeps the project useful for learning: every syntax rule is traceable
from the source representation to the corresponding Rust evaluation logic.
