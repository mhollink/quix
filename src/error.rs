//! Structured diagnostics keep the error phase and line separate from prose, so tests and callers need not parse error messages.

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Layout,
    Lexer,
    Parser,
    Link,
    Runtime,
    Exception,
}

impl fmt::Display for Phase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Location {
    pub physical_line: usize,
    pub line_number: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub phase: Phase,
    pub location: Location,
    pub message: String,
    /// An originating module filename, or <main> for captured entry-point errors.
    pub source_file: Option<String>,
}

impl Error {
    pub(crate) fn new(phase: Phase, location: Location, message: impl Into<String>) -> Self {
        Self {
            phase,
            location,
            message: message.into(),
            source_file: None,
        }
    }

    /// Keep a nested module's original location when errors cross call frames.
    pub(crate) fn in_file(mut self, filename: impl Into<String>) -> Self {
        if self.source_file.is_none() {
            self.source_file = Some(filename.into());
        }
        self
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The user-facing diagnostic is intentionally less helpful than the
        // structured Error. Every consumer (CLI, WebAssembly and DIAGNOSTIC)
        // uses this same format. Never fall back to physical coordinates.
        write!(f, "Error")?;
        if let Some(number) = self.location.line_number {
            write!(f, " at 0x{number:X}")?;
        }
        write!(f, ": {}", self.message)
    }
}

impl std::error::Error for Error {}

/// Keep the error classification consistent across runtime components.
pub(crate) fn runtime(location: Location, message: impl Into<String>) -> Error {
    Error::new(Phase::Runtime, location, message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_uses_only_the_hexadecimal_label_and_message() {
        for phase in [
            Phase::Layout,
            Phase::Lexer,
            Phase::Parser,
            Phase::Link,
            Phase::Runtime,
            Phase::Exception,
        ] {
            let error = Error::new(
                phase,
                Location {
                    physical_line: 5,
                    line_number: Some(50),
                },
                "expected an integer",
            )
            .in_file("Math.qxm");
            assert_eq!(error.to_string(), "Error at 0x32: expected an integer");
            assert_eq!(error.phase, phase);
            assert_eq!(error.location.physical_line, 5);
            assert_eq!(error.location.line_number, Some(50));
            assert_eq!(error.source_file.as_deref(), Some("Math.qxm"));
        }
    }

    #[test]
    fn zero_is_a_label_but_an_absent_label_is_not() {
        for (line_number, expected) in [
            (Some(0), "Error at 0x0: invalid source"),
            (None, "Error: invalid source"),
        ] {
            let error = Error::new(
                Phase::Layout,
                Location {
                    physical_line: 1,
                    line_number,
                },
                "invalid source",
            );
            assert_eq!(error.to_string(), expected);
        }
    }
}
