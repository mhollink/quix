//! The Quix language implementation. The CLI is intentionally kept separate.
mod ast;
mod environment;
mod error;
mod interpreter;
mod lexer;
mod parser;
mod source;
mod token;
mod value;

pub use error::{Error, Location, Phase};
pub use interpreter::Execution;

/// Validate and parse the complete source without executing it.
pub fn check(source: &str) -> Result<(), Error> {
    parser::parse(source).map(|_| ())
}

/// Parse the complete program and then execute it in a fresh environment.
pub fn run(source: &str) -> Result<Execution, Error> {
    let program = parser::parse(source)?;
    interpreter::execute(&program)
}
