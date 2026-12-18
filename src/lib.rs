//! Quix language implementation. The CLI is intentionally kept separate.
//! Parsing and linking happen before execution, keeping diagnostics
//! deterministic and preventing malformed modules from running any code.

mod ast;
mod environment;
mod error;
mod interpreter;
mod lexer;
mod linker;
mod memory;
mod parser;
mod source;
mod streams;
mod token;
mod value;

pub use error::{Error, Location, Phase};
pub use interpreter::Execution;

use std::io::{self, BufRead, Write};

/// Validate and parse standalone source without executing it.
/// Programs with INCLUDE require check_with_loader instead.
pub fn check(source: &str) -> Result<(), Error> {
    check_with_loader(source, |_| Err("no source loader provided".to_owned()))
}

/// Parse and execute a standalone program in a fresh environment.
/// Programs with INCLUDE require run_with_loader instead.
/// Input is empty; use run_with_io for programs that read input.
pub fn run(source: &str) -> Result<Execution, Error> {
    run_with_loader(source, |_| Err("no source loader provided".to_owned()))
}

/// Syntax-check a program and verify all declared module signatures.
/// The loader receives only validated ModuleName.qxh and ModuleName.qxm names.
pub fn check_with_loader(
    source: &str,
    loader: impl FnMut(&str) -> Result<String, String>,
) -> Result<(), Error> {
    linker::link(parser::parse(source)?, loader).map(|_| ())
}

/// Parse, link and execute a program with empty input and buffered output.
/// Use run_with_loader_and_io for interactive programs.
/// The caller controls where module contents come from; the interpreter does
/// not know whether they came from the filesystem, an in-memory fixture, etc.
pub fn run_with_loader(
    source: &str,
    loader: impl FnMut(&str) -> Result<String, String>,
) -> Result<Execution, Error> {
    let mut output = Vec::new();
    let exit_code = run_with_loader_and_io(source, loader, &mut io::empty(), &mut output)?;
    // DISPLAY writes only UTF-8 through Rust's formatting machinery.
    // The byte vector is local, so no external writer can invalidate that.
    let output = String::from_utf8(output).expect("Quix output is UTF-8");
    Ok(Execution { output, exit_code })
}

/// Run a standalone program using caller-supplied streams. Returns the exit
/// code; output is written and flushed incrementally, not returned in a buffer.
/// ACCEPT at end of input produces a catchable Runtime error.
pub fn run_with_io(
    source: &str,
    input: &mut dyn BufRead,
    output: &mut dyn Write,
) -> Result<u8, Error> {
    run_with_loader_and_io(
        source,
        |_| Err("no source loader provided".to_owned()),
        input,
        output,
    )
}

/// Parse and link everything before touching either stream, then execute.
/// An injected BufRead and Write make this usable with both terminal handles
/// and deterministic in-memory test fixtures. Already-written output and
/// consumed input are not rolled back if execution fails.
pub fn run_with_loader_and_io(
    source: &str,
    loader: impl FnMut(&str) -> Result<String, String>,
    input: &mut dyn BufRead,
    output: &mut dyn Write,
) -> Result<u8, Error> {
    let program = linker::link(parser::parse(source)?, loader)?;
    interpreter::execute(&program, input, output)
}
