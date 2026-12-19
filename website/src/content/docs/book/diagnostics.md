---
title: 14. Diagnostics
description: Understand Quix diagnostic phases and hexadecimal source labels.
sidebar:
  order: 14
---

Quix keeps the diagnostic phase, one-based physical line index, declared
numbered label and originating module filename when available.
The CLI, playground and DIAGNOSTIC function intentionally show only
`Error at 0x3C: <message>` (or `Error: <message>` when no numbered label is
available). Finding the line is the programmer's responsibility. Structured
API callers can still access the original diagnostic fields.

| Phase | Meaning |
| --- | --- |
| Layout | Broken physical source rules |
| Lexer | Invalid tokens |
| Parser | Invalid structure or grammar |
| Link | Missing or inconsistent headers or modules |
| Runtime | Execution failed |
| Exception | Explicitly thrown diagnostic |

For example, the decimal label 000060 is reported as `0x3C`.
Both represent the number sixty; the source itself remains decimal.

Use `quix check` to validate layout, syntax and linking without
execution. `quix run` executes the program after those checks succeed.
Runtime and Exception diagnostics can be handled by the language's
exception mechanisms, unlike errors discovered before execution.

Uncaught execution and source-related errors cause CLI exit status 1.
Invalid CLI arguments produce status 2. A normal program exit can also use
a nonzero status intentionally.
