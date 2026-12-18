//! Translate Quix's line-oriented I/O into Rust's standard stream traits.
//! The interpreter never needs to know whether these streams are a terminal,
//! a pipe, a file or an in-memory test fixture.

use crate::ast::{Truth, Type};
use crate::error::{runtime, Error, Location};
use crate::value::Value;
use std::io::{BufRead, Write};

pub(crate) struct Streams<'a> {
    input: &'a mut dyn BufRead,
    output: &'a mut dyn Write,
}

impl<'a> Streams<'a> {
    pub(crate) fn new(input: &'a mut dyn BufRead, output: &'a mut dyn Write) -> Self {
        Self { input, output }
    }

    pub(crate) fn display(&mut self, value: &Value, location: Location) -> Result<(), Error> {
        // Flush each DISPLAY: a prompt must be visible before ACCEPT blocks,
        // even when stdout is a pipe or a buffered stream rather than a TTY.
        writeln!(self.output, "{value}")
            .and_then(|_| self.output.flush())
            .map_err(|error| runtime(location, format!("DISPLAY output failed: {error}")))
    }

    pub(crate) fn accept(&mut self, kind: &Type, location: Location) -> Result<Value, Error> {
        // Reject unsupported destinations before reading anything. Programs
        // catching this error must not accidentally lose their next input.
        if !matches!(kind, Type::String | Type::Integer | Type::Boolean) {
            return Err(runtime(
                location,
                "ACCEPT INPUT requires an INTEGER, STRING or BOOLEAN variable",
            ));
        }

        let mut line = String::new();
        let bytes = self
            .input
            .read_line(&mut line)
            .map_err(|error| runtime(location, format!("ACCEPT INPUT read failed: {error}")))?;
        // A blank line contains a newline byte; zero bytes means EOF instead.
        // Silently treating EOF as an empty string could cause endless loops.
        if bytes == 0 {
            return Err(runtime(location, "ACCEPT INPUT reached end of input"));
        }

        // Remove the line terminator, not meaningful whitespace. A final
        // nonempty line without a newline is also a valid input record.
        if line.ends_with('\n') {
            line.pop();
            if line.ends_with('\r') {
                line.pop();
            }
        }

        match kind {
            Type::String => Ok(Value::String(line)),
            Type::Integer => line
                .parse::<i64>()
                .map(Value::Integer)
                .map_err(|_| runtime(location, "ACCEPT INPUT expected a signed 64-bit INTEGER")),
            Type::Boolean => match line.as_str() {
                "YES" => Ok(Value::Boolean(Truth::Yes)),
                "NO" => Ok(Value::Boolean(Truth::No)),
                "PERHAPS" => Ok(Value::Boolean(Truth::Perhaps)),
                _ => Err(runtime(
                    location,
                    "ACCEPT INPUT expected YES, NO or PERHAPS",
                )),
            },
            // The destination check above deliberately precedes the read.
            _ => unreachable!("unsupported input type was checked before reading"),
        }
    }
}
