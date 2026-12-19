---
title: 14. Diagnostics
description: Understand Quix diagnostic phases and hexadecimal source labels.
sidebar:
  order: 14
---

Quix reports the stage that detected a problem, a one-based physical line
index and, where available, the declared numbered label in hexadecimal.
Linked file diagnostics also identify the originating file when available.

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
