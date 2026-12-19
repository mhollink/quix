---
title: 1. Physical source
description: Learn the strict layout rules before writing any Quix program.
sidebar:
  order: 1
---

Quix rejects source layout errors before the lexer considers your instructions.

- Every physical line begins with six ASCII decimal digits. Labels range from
  `000000` to `999999` and must increase strictly. They need not be consecutive.
- Nonempty source text starts after a single mandatory space.
- Each physical line contains at most 72 Unicode scalar values, including the
  line number and indentation, but excluding the line terminator.
- Use four spaces per block indentation level, after the mandatory separator.
  Exception: function prototypes use two spaces.
- Tabs are forbidden, even within strings and comments.
- A source file ends with a newline. LF and CRLF are accepted.
- Blank lines still need a number. Long statements cannot be continued.

## The line-number budget

```quix
000010 IDENTIFICATION DIVISION;
000020 PROGRAM-ID. HelloWorld;
000030
000040 PROCEDURE DIVISION;
000050     DISPLAY "Hello" . " World!";
000060     EXIT PROGRAM WITH 0;
000070 END PROGRAM HelloWorld;
```

Line 000030 is a legal numbered spacer. The six digits and the separator
leave 65 characters for an unindented instruction, or 61 for a top-level
procedure statement.

## Comments

A `//` outside a string introduces a comment. A numbered comment-only line
behaves like a numbered spacer. Comment text still counts toward the limit,
and tabs are still forbidden. In a quoted string, slash characters are literal.

```quix
000010 IDENTIFICATION DIVISION; // required
000020 PROGRAM-ID. Comment;
000030 PROCEDURE DIVISION;
000040     DISPLAY "https://example.com";
000050     EXIT PROGRAM WITH 0;
000060 END PROGRAM Comment;
```

Save with UTF-8 so the actual multiplication and division symbols are
preserved. Formatting is your responsibility.
