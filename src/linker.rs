//! Link imported headers and module bodies into the parsed program. Loading
//! is supplied by the caller so unit tests can use an in-memory map and the
//! language core does not read arbitrary paths from the filesystem.

use crate::ast::Program;
use crate::error::{Error, Phase};
use crate::parser;

pub(crate) fn link(
    mut program: Program,
    mut load: impl FnMut(&str) -> Result<String, String>,
) -> Result<Program, Error> {
    for import in &program.imports {
        // Only parser-validated module identifiers reach this point.
        let header_name = format!("{}.qxh", import.name);
        let module_name = format!("{}.qxm", import.name);
        let mut read = |filename: &str| {
            load(filename).map_err(|message| {
                Error::new(
                    Phase::Link,
                    import.location,
                    format!("cannot load {filename}: {message}"),
                )
            })
        };
        let header = read(&header_name)?;
        let implementation = read(&module_name)?;
        let functions = parser::parse_module(&import.name, &header, &implementation)?;
        for (name, function) in functions {
            // A qualified name can never collide with an unqualified local
            // declaration, and the parser rejects duplicate include names.
            let qualified = format!("{}::{name}", import.name);
            program.functions.insert(qualified, function);
        }
    }
    Ok(program)
}
