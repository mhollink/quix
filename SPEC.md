# Quix language specification

**Revision:** 0.10.0

This document describes the intended behavior of the interpreter, not
every feature under consideration for the language.

## 1. Physical source

- A source file is UTF-8 and ends in a line feed. LF and CRLF are accepted.
- Each physical line contains exactly six leading ASCII decimal digits.
- A line number is an unsigned decimal label in the range 000000–999999.
  Leading zeroes are compulsory. Labels must be strictly increasing.
- A bare line number or a number followed by spaces is a numbered spacer.
  Unnumbered blank lines are not allowed.
- For nonempty source text, the number is followed by one ASCII space.
  The four indentation spaces per nesting level come *after* that separator.
- Tabs are forbidden anywhere, including inside strings and comments.
- `//` begins a comment outside a quoted string; the rest of the physical
  line is ignored after validating line length, numbering and tabs. Spaces
  immediately preceding a comment are ignored. A numbered comment-only line
  behaves as a numbered spacer; slash characters inside strings are literal.
- No physical line may exceed 72 Unicode scalar values, excluding its LF
  or CRLF terminator. This is a character count, not a UTF-8 byte limit or
  terminal display-width limit.
- Each statement occupies exactly one physical line. Continuation syntax is
  absent. Numbered spacers are allowed between declarations and statements,
  before the first declaration and after the program end.

## 2. Program structure

Ignoring numbered spacers, a program contains, in order:

```ebnf
program   = identification, program_id, { include }, [ declaration_division ],
            procedure, block, exit, { function }, end ;
include   = "INCLUDE", string, ";" ;
declaration_division = "DECLARATION DIVISION;", { prototype } ;
prototype = "DECLARE FUNCTION", identifier, "(", [ types ], ")",
            "RETURNS", type, ";" ;
types     = parameter_type, { ",", parameter_type } ;
function  = "FUNCTION", identifier, "(", [ parameters ], ")",
            "RETURNS", type, ";", function_block,
            "END FUNCTION ", identifier, ";" ;
parameters = parameter, { ",", parameter } ;
parameter = variable, ":", parameter_type ;
parameter_type = type, [ "BY", ( "VALUE" | "REFERENCE" | "REF" ) ] ;
function_block = { declaration | assignment | display | accept | if | perform | match |
                   attempt | throw | return } ;
return = "RETURN", expression, ";" ;
block     = { declaration | assignment | display | accept | if | perform | match |
              attempt | throw } ;
identification = "IDENTIFICATION DIVISION;" ;
program_id     = "PROGRAM-ID. ", identifier, ";" ;
procedure      = "PROCEDURE DIVISION;" ;
declaration    = "LET", variable, ":", type, "=", expression, ";" ;
assignment     = "SET", target, "TO", expression, ";" ;
target         = place, [ "[", expression, "]" ] ;
place          = variable | "*", expression | "(", place, ")" ;
display        = "DISPLAY", expression, ";" ;
accept         = "ACCEPT INPUT INTO", variable, ";" ;
if             = "IF", expression, "THEN;", block,
                 [ "OTHERWISE;", block ], "END IF;" ;
perform        = "PERFORM VARYING", variable, "FROM", expression,
                 "BY", expression, "UNTIL", expression, ";",
                 block, "END PERFORM;" ;
match          = "MATCH", expression, { ",", expression }, "WITH;",
                 arm, { arm }, "END MATCH;" ;
arm            = "|", pattern, { ",", pattern }, "=>",
                 ( ";" , block | declaration | assignment | display | accept | return | throw ) ;
attempt        = "ATTEMPT;", block, catch, { catch }, "FINALLY;", block,
                 "END ATTEMPT;" ;
catch          = "CATCH", ( "RUNTIME" | "EXCEPTION" | "ANY" ), "INTO",
                 variable, ";", block ;
throw          = "THROW EXCEPTION WITH", expression, ";" ;
pattern        = "_" | variable | integer | "-" , integer | string |
                 "YES" | "NO" | "PERHAPS" |
                 "[", [ pattern, { ",", pattern } ], "]" ;
exit           = "EXIT PROGRAM WITH", expression, ";" ;
end            = "END PROGRAM ", identifier, ";" ;
type           = "INTEGER" | "STRING" | "BOOLEAN" | "ARRAY OF", type |
                 "POINTER TO", type | "EXCEPTION" ;
```

Header and closing lines must match their exact spelling and spacing with no
indentation after the separator. Procedure statements require four spaces,
nested blocks add four spaces at each level, and their terminators align with
the opening statement. `OTHERWISE;`, `END IF;`, `END PERFORM;`,
`FINALLY;` and `END ATTEMPT;` are exact spellings. Empty blocks are allowed. Within tokenized lines, ASCII spaces
between tokens are optional whenever token boundaries remain unambiguous.
Keywords and program names are case-sensitive; the two program names must
match. Identifiers start with an ASCII letter or underscore, followed by
ASCII letters, digits or underscores.

All statements and block markers require semicolons. EXIT is valid only as
the final top-level procedure statement; it is forbidden in nested blocks
and functions. RETURN is valid only within a function, including its nested
blocks. The DECLARATION DIVISION is optional, but each function definition
requires an exact prior prototype. Its prototype lines use exactly two
indentation spaces. Function headers and closing markers are unindented.
Function bodies use the normal four-space block rule. All definitions appear
after the procedure's EXIT and before END PROGRAM.

## 3. Values and variables

| Type            | Representation                                                                |
|-----------------|-------------------------------------------------------------------------------|
| INTEGER         | Signed 64-bit integer                                                         |
| STRING          | UTF-8 text                                                                    |
| BOOLEAN         | YES, NO, PERHAPS                                                              |
| ARRAY OF type   | Homogeneous, fixed-length sequence of values                                  |
| POINTER TO type | Typed non-owning reference to a binding, or typed null                        |
| EXCEPTION       | A captured execution diagnostic (phase, message and original source location) |

An unsigned integer literal consists of one or more ASCII digits and must
fit in a signed 64-bit integer. Negative values are expressed with unary
minus; the minimum signed integer can be constructed with arithmetic even
though its positive magnitude cannot be written as a single literal.

String literals use double quotes and support three escape sequences:
backslash-quote, backslash-backslash and backslash-n (newline).
Raw physical newlines in strings are not supported.

Variables use `$` followed by an ASCII letter or underscore and then zero or
more ASCII letters, digits or underscores. Variable names are ASCII
case-insensitive. They must be declared with LET before use. Each block has a lexical scope. LET declares in the current
scope; duplicate
names in that scope are errors. An inner declaration may shadow an outer one.
SET updates the nearest visible binding. Initializers and assignments must
match the declared type exactly. Each selected branch and each loop iteration
gets a fresh scope; all variables declared there disappear on leaving it.

Arrays have an explicit element type and may be empty or nested. An array
literal uses `[type: expression, expression]`, including `[INTEGER:]` for an
empty integer array. All elements must exactly match the specified type.
Ordinary LET, SET and return values copy strings and arrays. Function parameter
passing has separate rules below. A copied pointer still denotes the same
binding; an array containing pointers copies the pointer values, not their
targets. An array's length cannot be changed in
place, but a binding may be assigned a same-type array of a different length.

SET permits one array index on a variable or a dereferenced pointer on its
left side, e.g. `SET $a[0] TO 42;` or `SET (*$p)[0] TO 42;`. Nested
indexing is permitted when reading but not in an assignment target. The target
binding and its index are evaluated before the assigned expression.
Indexed string assignment is forbidden; SET may replace a complete string.

## 4. Expressions

An expression is an integer literal, string literal, Boolean literal, variable, unary minus,
parenthesized expression, function call, array literal, indexed expression,
LENGTH call, typed NULL, address-of, dereference or binary operation.
A call is a case-sensitive identifier, optionally qualified as Module::name,
followed by a parenthesized, comma-separated argument list. An empty list is permitted.

| Precedence (high to low) | Operators                                    | Operand types                                    |
|--------------------------|----------------------------------------------|--------------------------------------------------|
| 6                        | Postfix `[index]`                            | ARRAY or STRING, INTEGER                         |
| 5                        | Unary `-`, `&`, `*`                          | INTEGER, addressable place, POINTER respectively |
| 4                        | `×`, `÷`, `%`                                | INTEGER, INTEGER                                 |
| 3                        | `+`, `-`                                     | INTEGER, INTEGER                                 |
| 2                        | `.`                                          | Any supported pair                               |
| 1                        | `==`, `!=`, `IS EQUAL TO`, `IS NOT EQUAL TO` | Same type                                        |
| 1                        | `<`, `<=`, `>`, `>=`                         | INTEGER, INTEGER                                 |

Binary operators of equal precedence associate left to right. Unary operators
associate to the right. Parentheses override precedence.

Postfix indexing binds tighter than unary minus. Arrays use zero-based
indices; strings use one-based Unicode scalar indices. A string index
returns a STRING of one Unicode scalar. Both forms reject negative or
out-of-range indices and noninteger indices. LENGTH accepts one array or
string and returns its element count or Unicode scalar count as an INTEGER.
LENGTH is reserved as a function name. Arrays display as bracketed, comma-
separated values and compare structurally with arrays of the same element
type. Concatenation uses the same printable representation.

Integer arithmetic is checked; overflow, division by zero and remainder by
zero produce runtime errors. Division truncates toward zero. Remainder
follows the dividend's sign. Concatenation creates a STRING by converting
both operands to their ordinary decimal or string representation. Boolean values print as YES, NO or PERHAPS. Equality
compares same-type
values and returns YES or NO (even PERHAPS equals itself). Ordered comparisons
are integer-only. No other implicit type conversion takes place.

ASCII asterisk and single slash are not legal arithmetic operators. Asterisk
is the prefix pointer dereference operator; slash-slash begins a comment.

### Pointer semantics

`POINTER TO type` declares a typed pointer; its pointed-to type may itself be
an array or pointer. `&$x` takes the address of a declared variable. More
generally the address-of operator accepts an addressable place: a variable or
a dereference (including parentheses around either). Array elements are not
independently addressable. `&$array[0]` is invalid.

`*$p` reads a pointer's target; `SET *$p TO expr;` mutates the same binding.
Dereference and address-of share unary-minus precedence, below postfix
indexing, so `(*$p)[0]` indexes the array pointed to by p. `NULL(INTEGER)`
creates a typed null pointer; NULL requires the exact pointed-to type.
Pointer assignment and mutation obey exact type compatibility.

A pointer does not extend the lifetime of a variable. After the variable's
scope or function frame loses all owning aliases, its pointers are dangling.
Null and dangling pointers can be stored, copied, compared and displayed,
but cannot be dereferenced. Copies compare by target identity and pointee
type (typed nulls of the same type compare equal; dangling identity remains
stable). Printing a pointer produces POINTER, DANGLING or NULL, never a host
address. Pointer arithmetic, raw integer addresses, manual allocation and
release are absent; all pointer errors are checked runtime errors.

## 5. Execution

Execution begins with an empty variable environment. LET evaluates and stores
a typed value. DISPLAY and ACCEPT INPUT use the shared streams described
below.

IF evaluates its condition exactly once. YES selects the first block; NO
selects OTHERWISE, if present. PERHAPS and non-Boolean conditions fail at
runtime. PERFORM requires a previously declared INTEGER counter; FROM and BY
evaluate once, before the counter is assigned. BY must be nonzero. UNTIL is
evaluated before every iteration, including the first; YES ends the loop and
NO runs the body. After each iteration, the interpreter adds the saved step
to the counter's current value using checked arithmetic. The final counter
remains visible. Negative steps are allowed. There is no implicit iteration
limit.

EXIT PROGRAM WITH evaluates an INTEGER exit status between 0 and 255,
inclusive, and completes execution. The CLI uses the specified status as its
process exit code. Output is written as execution progresses, even if an
error subsequently escapes all handlers. Handled exceptions do not undo
previous output, consumed input or assignments. Exit statuses other than
zero are valid Quix program results.

The interpreter parses and links the entire program before execution. The
public `check` function validates syntax, physical layout and module signatures;
it does not evaluate statements, consume input, or perform a separate
semantic/type-check pass.

### Input and output

DISPLAY evaluates its expression once, writes its printable representation
followed by LF to the shared output stream, and flushes the stream before the
next statement. The CLI supplies standard output. There is no implicit
prompt and no option to suppress the trailing newline.

ACCEPT INPUT INTO $variable reads one logical line from the shared input
stream, standard input in the CLI. The target must be an existing variable
in scope, not an expression, literal, indexed element or dereference.
A reference parameter is an existing variable: input assignment through it
updates the same underlying slot as SET. Names follow the ordinary
case-insensitive variable lookup rules.

The target's declared type determines how the line is interpreted:

| Destination type          | Accepted input                                                           |
|---------------------------|--------------------------------------------------------------------------|
| STRING                    | Any valid UTF-8 text, including an empty line                            |
| INTEGER                   | Optional ASCII + or - followed by ASCII decimal digits, within i64 range |
| BOOLEAN                   | Exactly YES, NO or PERHAPS                                               |
| ARRAY, POINTER, EXCEPTION | Unsupported                                                              |

One trailing LF is removed, with its immediately preceding CR if present.
All other whitespace is retained. The final nonempty line of a stream
may lack a newline. A blank line is a valid STRING input, not end of input.
Input is data rather than source: no line numbers, semicolons, comments,
72-character limit or source literal escaping are applied to it. Integer
and Boolean input do not trim whitespace or perform implicit coercion.

An undeclared or unsupported destination fails before any input is read.
A conversion failure consumes that line, but the variable retains its old
value. End of input, invalid UTF-8, read failures, conversion failures, and
write or flush failures are Runtime errors at the ACCEPT or DISPLAY
statement. They can be caught by CATCH RUNTIME or CATCH ANY. Input is not
automatically retried, and consumed input or written output cannot be
rolled back. A failed host read or write may have consumed or transmitted
partial data before reporting the failure.

All functions and linked modules use the same streams, including during
exception handling and recursive calls. The CLI writes diagnostics to
standard error and accepts piped or redirected input without extra syntax.

The public library functions run and run_with_loader retain the previous
buffered convenience interface: they use empty input and return an Execution
containing output and exit code only on success. They never read the host
terminal. The public run_with_io and run_with_loader_and_io functions accept
caller-provided BufRead and Write streams and return the exit code on success.
They leave stream contents available even on an execution error. Parsing
and linking finish before either stream is used.

The WebAssembly host adapter introduced in revision 0.10.0 uses these same
public library functions and does not change the Quix language grammar.
It supplies a UTF-8 string as input and a byte vector as output. A browser
caller must supply its complete input before executing; ACCEPT does not
wait for a new browser event. Output is returned after execution, including
any output written before an uncaught error. A caller-supplied collection
of complete header and module sources replaces filesystem module loading.
The adapter returns structured diagnostics and does not translate normal
nonzero Quix exit codes into language errors. See [wasm/README.md](wasm/README.md)
for the host API.

### Functions and recursion

Each declared function must have exactly one definition. The parser rejects
duplicate declarations/definitions, mismatched names, parameter types and passing modes,
return type and duplicate parameter variables. Parameter names are not part
of the prototype. Variables are ASCII case-insensitive; function names are
case-sensitive. YES, NO, PERHAPS, LENGTH, NULL, MESSAGE, PHASE and DIAGNOSTIC
are reserved and cannot be function names.

Arguments resolve or evaluate left to right in the caller, after checking
the function name, arity and call depth. They then bind in a fresh invocation
scope. Functions cannot directly access caller or procedure variables, but
reference arguments and pointers intentionally allow access to shared storage.

| Type                        | Default passing mode                                          |
|-----------------------------|---------------------------------------------------------------|
| INTEGER, BOOLEAN, EXCEPTION | BY VALUE                                                      |
| STRING                      | Alias if addressable, otherwise use private temporary storage |
| ARRAY OF type               | BY VALUE (backward compatible)                                |
| POINTER TO type             | BY VALUE (copy pointer, not target)                           |

Any parameter can explicitly specify BY VALUE or BY REFERENCE (short form
BY REF) after its type in both prototype and definition. Explicit reference
arguments must designate a complete variable or dereference, not a literal,
computed expression or array element. Their binding type must match exactly.
The implicit STRING mode accepts non-addressable expressions by evaluating
them into fresh temporary slots. Passing modes are checked as part of the
signature; explicit BY VALUE matches a default value parameter, while
implicit STRING differs from explicit BY REFERENCE and BY VALUE.

Reference parameters own another handle to the caller's binding throughout
the call. Mutating a reference changes the caller's storage; mutating an
ordinary parameter changes only its local slot. Returning a pointer to a
local or temporary produces a dangling pointer, while returning the address
of a reference parameter may remain valid as long as a caller owns it. DISPLAY
and ACCEPT share the program streams. RETURN can occur anywhere
within the function's nested blocks and exits the function after any pending
FINALLY blocks have run.
Falling through without RETURN, incorrect argument count/types, an undeclared
call, a return type mismatch or more than 64 simultaneously active function
calls results in a runtime error. Recursion and mutual recursion are allowed.

`check` validates prototypes against definitions, but does not check calls,
type compatibility of expressions or return paths.

### Pattern matching

MATCH evaluates one or more subject expressions left to right, exactly once.
Arms must be one indentation level deeper than MATCH and END MATCH aligns
with MATCH. Every arm has as many patterns as subjects. Each pattern is one
of:

- `_`: wildcard matching anything.
- Integer, negative integer, string or Boolean literal: exact type and value.
- `$name`: binds the subject by value in the arm's new scope.
- `[pattern, ...]`: matches an array of exactly that length and recursively
  matches each element. The empty pattern `[]` matches any empty array.

Arms are tried in source order. The first successful match runs. Failed arms
discard all partially collected bindings. Case-insensitively duplicate
binding names within one arm (including nested array patterns) are syntax
errors. An arm may contain one inline LET, SET, DISPLAY, ACCEPT, THROW or function RETURN
statement, or put `=>;` at the end of the arm header and place a block one
further indentation level below it. A selected arm creates a fresh lexical
scope and can shadow outer names; assignments follow the normal scope rules.
RETURN propagates out of a function normally. There is no fallthrough.
A match with no applicable arm is a runtime error; exhaustive checking is
not performed by `check`.

### Exception handling

An ATTEMPT consists of an attempted block, one or more CATCH clauses,
a compulsory FINALLY block (which may be empty), and END ATTEMPT. CATCH,
FINALLY and END ATTEMPT align with ATTEMPT; their bodies are indented one
level deeper.

Each CATCH must specify a selector and a variable: CATCH RUNTIME INTO
$problem, CATCH EXCEPTION INTO $problem, or CATCH ANY INTO $problem
(terminated with a semicolon). RUNTIME selects interpreter-generated errors;
EXCEPTION selects explicit user-thrown exceptions; ANY selects either.
Each selector may appear at most once in an ATTEMPT and ANY must be last.
Only the first applicable handler executes. Layout, Lexer, Parser and Link
errors take place before execution and cannot be caught.

THROW EXCEPTION WITH accepts an expression of type STRING or EXCEPTION.
A STRING creates a new diagnostic with phase Exception and the throwing
statement's source location. An EXCEPTION propagates the stored diagnostic
unchanged, retaining its original phase, source and line number.
Other operand types produce a runtime error.

When a handler is selected, the specified variable is implicitly declared
as EXCEPTION in a new lexical scope containing the handler body. It may
shadow an outer variable but is not visible in FINALLY or after the attempt.
The attempted block and FINALLY also have separate lexical scopes. Exception
values may be copied, stored, passed as arguments or returned normally. The
diagnostic itself is immutable (the binding may be reassigned to another
EXCEPTION). Exception equality compares all diagnostic fields. DISPLAY and
concatenation use the formatted diagnostic described in section 6.

The built-in expressions MESSAGE(exception), PHASE(exception) and
DIAGNOSTIC(exception) each require one EXCEPTION argument and return a
STRING. MESSAGE returns the text alone, PHASE the uppercase selector
RUNTIME or EXCEPTION, and DIAGNOSTIC the same formatted diagnostic used
by the CLI. All three are reserved function and module names.
Captured entry-point errors have the source label `<main>`; captured module
errors carry their original .qxm filename. Rethrows preserve that label
when crossing function and module boundaries.

Regardless of whether the attempted block succeeds, returns, or fails,
FINALLY runs once, after any applicable catch. Errors raised inside a
handler or in FINALLY cannot be caught by sibling handlers of the same
ATTEMPT; they can be caught by an enclosing ATTEMPT. A normally completing
FINALLY preserves the pending outcome (normal continuation, function
return, or unhandled error). If FINALLY itself returns or raises an error,
that new outcome replaces the previous one. In particular, RETURN from
FINALLY can suppress an exception. EXIT remains forbidden inside any
of these blocks.

Exception handling does not roll back earlier assignments, consumed input or
written output. Scopes are left normally on all control-flow paths, including
an exception; pointers to expired locals become dangling.

### Headers and modules

The main program may include zero or more distinct headers after PROGRAM-ID
and before any declaration or procedure division. An include is an unindented
`INCLUDE "Module.qxh";` statement. Module names consist of an ASCII letter
or underscore followed by ASCII letters, digits or underscores and are
case-sensitive. The reserved function names are also reserved module names. Paths,
directory separators, other extensions and duplicate includes are rejected.

The loader reads both `Module.qxh` and `Module.qxm`. They are independent
numbered UTF-8 sources; all physical layout rules apply to each file.

```ebnf
header = "HEADER-ID. ", identifier, ";",
         declaration_division, "END HEADER ", identifier, ";" ;
module = "MODULE-ID. ", identifier, ";",
         { function }, "END MODULE ", identifier, ";" ;
```

The header and module names must equal the included filename stem. The
declaration division uses two-space indentation. A module must define every
prototype exactly once with the correct signature, and may not define a
function without a prototype. The module cannot itself include files or have
a procedure division. All declared functions are exported.

The main program invokes imported functions as `Module::name(args)`.
Local functions and imported functions use separate namespaces. Inside a
module, a function can call another function in that module with an
unqualified name or its own namespace qualifier. It cannot call a main
program function or another module. Unqualified calls from main never
implicitly search imported namespaces. Calls still use isolated frames with the passing modes defined above.

The CLI resolves file names relative to the entry point's parent directory.
The library functions `check_with_loader` and `run_with_loader` accept a
caller-defined loader from filename to UTF-8 String or error message. The
standalone `check` and `run` functions reject included files when no loader
is supplied. Missing files produce a Link error at the INCLUDE line.
Malformed or inconsistent module sources retain their own file and numbered
line in the structured error. Syntax checking always links every include
without running any code.

## 6. Diagnostics

Every source-related error has a phase (Layout, Lexer, Parser, Link, Runtime or Exception),
a physical line index (one-based), and, where available, a declared line
number. Linked file diagnostics also retain the originating filename when
available. These fields are kept in the structured diagnostic for callers,
exception handling and tests.

The shared human-readable format is `Error at 0x32: <message>` for declared
line 000050, using uppercase hexadecimal digits without zero padding. If
a numbered label is unavailable, the format is simply `Error: <message>`.
The phase, physical line index and originating filename are not included as
prefixes or location annotations. The CLI, WebAssembly `formatted` field and
`DIAGNOSTIC` all use this format.

Syntax failures and uncaught execution errors produce process exit status 1. Invalid CLI
arguments return 2. File-reading or output errors return 1.

## 7. Out of scope

Pointer arithmetic, manual heap allocation, nested module includes,
imports across module namespaces, general static semantic analysis and native
code generation are not part of revision 0.10.0.
