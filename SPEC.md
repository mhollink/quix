# Quix language specification

**Revision:** 0.1.0 (initial subset)

This document describes the intended behavior of the starter interpreter, not
every feature under consideration for the language.

## 1. Physical source

- A source file is UTF-8 and ends in a line feed. LF and CRLF are accepted.
- Each physical line contains exactly six leading ASCII decimal digits.
- A line number is an unsigned decimal label in the range 000000–999999.
  Leading zeroes are compulsory. Labels must be strictly increasing.
- A bare line number or a number followed by spaces is a numbered spacer.
  Unnumbered blank lines are not allowed.
- For nonempty source text, the number is followed by one ASCII space.
  The four indentation spaces for statements come *after* that separator.
- Tabs are forbidden anywhere, including inside strings.
- No physical line may exceed 72 Unicode scalar values, excluding its LF
  or CRLF terminator. This is a character count, not a UTF-8 byte limit or
  terminal display-width limit.
- Each statement occupies exactly one physical line. Continuation syntax is
  absent. Numbered spacers are allowed between declarations and statements,
  before the first declaration and after the program end.

## 2. Program structure

Ignoring numbered spacers, a program contains, in order:

```ebnf
program   = identification, program_id, procedure,
            { declaration | display }, exit, end ;
identification = "IDENTIFICATION DIVISION;" ;
program_id     = "PROGRAM-ID. ", identifier, ";" ;
procedure      = "PROCEDURE DIVISION;" ;
declaration    = "LET", variable, ":", type, "=", expression, ";" ;
display        = "DISPLAY", expression, ";" ;
exit           = "EXIT PROGRAM WITH", expression, ";" ;
end            = "END PROGRAM ", identifier, ";" ;
type           = "INTEGER" | "STRING" ;
```

Header and closing lines must match their exact spelling and spacing with no
indentation after the separator. Statement lines require exactly four leading
ASCII spaces; within and after a statement, ASCII spaces between tokens are
optional whenever token boundaries remain unambiguous. Keywords are uppercase
and case-sensitive. The program names in the opening and closing declaration
must match exactly. A program name is an ASCII letter or underscore followed
by zero or more ASCII letters, digits or underscores.

All statements and declarations end in a semicolon. No statement may follow
the compulsory final exit statement.

## 3. Values and variables

| Type | Representation |
| --- | --- |
| INTEGER | Signed 64-bit integer |
| STRING | UTF-8 text |

An unsigned integer literal consists of one or more ASCII digits and must
fit in a signed 64-bit integer. Negative values are expressed with unary
minus; the minimum signed integer can be constructed with arithmetic even
though its positive magnitude cannot be written as a single literal.

String literals use double quotes and support three escape sequences:
backslash-quote, backslash-backslash and backslash-n (newline).
Raw physical newlines in strings are not supported.

Variables use `$` followed by an ASCII letter or underscore and then zero or
more ASCII letters, digits or underscores. Variable names are ASCII
case-insensitive. They must be declared with LET before use. Declarations are
immutable in this initial subset: redeclaration and assignment are not
supported. Initializer values must exactly match their declared type.

## 4. Expressions

An expression is an integer literal, string literal, variable, unary minus,
parenthesized expression or binary operation.

| Precedence (high to low) | Operators | Operand types |
| --- | --- | --- |
| 4 | Unary `-` | INTEGER |
| 3 | `×`, `÷`, `%` | INTEGER, INTEGER |
| 2 | `+`, `-` | INTEGER, INTEGER |
| 1 | `.` | Any supported pair |

Binary operators of equal precedence associate left to right. Unary minus
associates to the right. Parentheses override precedence.

Integer arithmetic is checked; overflow, division by zero and remainder by
zero produce runtime errors. Division truncates toward zero. Remainder
follows the dividend's sign. Concatenation creates a STRING by converting
both operands to their ordinary decimal or string representation. No other
implicit type conversion takes place.

ASCII asterisk and slash are not currently legal operators. Their future
roles are reserved conceptually, not implemented.

## 5. Execution

Execution begins with an empty variable environment. LET evaluates and stores
a typed value; DISPLAY evaluates a value and appends its printable
representation followed by LF to the output buffer.

EXIT PROGRAM WITH evaluates an INTEGER exit status between 0 and 255,
inclusive, and completes execution. The CLI writes buffered output on
successful interpretation and uses the specified status as its process exit
code. If any interpreter error occurs, no buffered output is returned or
printed. Exit statuses other than zero are valid Quix program results.

The interpreter parses the entire source before execution. The public
`check` function validates syntax and physical layout only; it does not
evaluate statements or perform a separate semantic/type-check pass.

## 6. Diagnostics

Every source-related error has a phase (Layout, Lexer, Parser or Runtime),
a physical line index (one-based), and, where available, a declared line
number. The CLI reports a declared line number in hexadecimal.

Syntax and runtime failures produce process exit status 1. Invalid CLI
arguments return 2. File-reading or output errors return 1.

## 7. Out of scope

Loops, conditionals, Boolean values, assignment, arrays, functions, modules,
comments, pointers, static semantic analysis and native code generation are
not part of revision 0.1.0.
