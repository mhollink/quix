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
        write!(
            f,
            "{} error at physical line {}",
            self.phase, self.location.physical_line
        )?;
        if let Some(number) = self.location.line_number {
            write!(f, " (Quix line 0x{number:X})")?;
        }
        if let Some(filename) = &self.source_file {
            write!(f, " in {filename}")?;
        }
        write!(f, ": {}", self.message)
    }
}

impl std::error::Error for Error {}

/// Keep the error classification consistent across runtime components.
pub(crate) fn runtime(location: Location, message: impl Into<String>) -> Error {
    Error::new(Phase::Runtime, location, message)
}
