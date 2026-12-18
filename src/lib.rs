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
mod token;
mod value;

pub use error::{Error, Location, Phase};
pub use interpreter::Execution;

/// Validate and parse standalone source without executing it.
/// Programs with INCLUDE require check_with_loader instead.
pub fn check(source: &str) -> Result<(), Error> {
    check_with_loader(source, |_| Err("no source loader provided".to_owned()))
}

/// Parse and execute a standalone program in a fresh environment.
/// Programs with INCLUDE require run_with_loader instead.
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

/// Parse, link and execute a program.
/// The caller controls where module contents come from; the interpreter does
/// not know whether they came from the filesystem, an in-memory fixture, etc.
pub fn run_with_loader(
    source: &str,
    loader: impl FnMut(&str) -> Result<String, String>,
) -> Result<Execution, Error> {
    let program = linker::link(parser::parse(source)?, loader)?;
    interpreter::execute(&program)
}
