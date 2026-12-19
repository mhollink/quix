//! Thin WebAssembly boundary for Quix. The interpreter, its values and
//! its language rules are owned by the native library, not this crate.

mod adapter;

use adapter::ModuleFiles;
use serde::Serialize;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

// wasm-bindgen generates a declaration file alongside the JS wrapper. The
// imported types below give its exports precise structural return types
// instead of exposing arbitrary JsValue as TypeScript's any.
#[wasm_bindgen(typescript_custom_section)]
const TYPESCRIPT_TYPES: &'static str = r#"
export type ModuleFiles = Readonly<Record<string, string>>;

export type DiagnosticPhase =
    | "Layout"
    | "Lexer"
    | "Parser"
    | "Link"
    | "Runtime"
    | "Exception";

export interface Diagnostic {
    phase: DiagnosticPhase;
    message: string;
    physicalLine: number;
    lineNumber: number | null;
    hexadecimalLineNumber: string | null;
    sourceFile: string | null;
    formatted: string;
}

export type CheckResult =
    | { ok: true; error: null }
    | { ok: false; error: Diagnostic };

export type ExecutionResult =
    | { ok: true; output: string; exitCode: number; error: null }
    | { ok: false; output: string; exitCode: null; error: Diagnostic };
"#;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(typescript_type = "ModuleFiles")]
    pub type JsModuleFiles;

    #[wasm_bindgen(typescript_type = "CheckResult")]
    pub type JsCheckResult;

    #[wasm_bindgen(typescript_type = "ExecutionResult")]
    pub type JsExecutionResult;
}

fn module_files(files: Option<JsModuleFiles>) -> Result<ModuleFiles, JsValue> {
    // The optional third argument makes a standalone program as easy to run
    // as before. Invalid JavaScript arguments are adapter errors, not Quix
    // diagnostics: they have no meaningful location in Quix source.
    match files {
        None => Ok(ModuleFiles::new()),
        Some(files) => serde_wasm_bindgen::from_value(files.into())
            .map_err(|error| JsValue::from_str(&format!("Invalid module files: {error}"))),
    }
}

fn serialize<T: Serialize, J: JsCast>(result: &T) -> Result<J, JsValue> {
    // Use null for absent values (rather than undefined), so that the objects
    // have a stable shape and can be passed through a worker or JSON-encoded.
    // The unchecked cast only attaches the declared TypeScript type to the
    // object we just constructed from one of our own serializable structs.
    result
        .serialize(&serde_wasm_bindgen::Serializer::json_compatible())
        .map(|value| value.unchecked_into())
        .map_err(|error| JsValue::from_str(&error.to_string()))
}

/// Parse and link without executing statements or consuming input.
#[wasm_bindgen]
pub fn check(source: &str, files: Option<JsModuleFiles>) -> Result<JsCheckResult, JsValue> {
    let files = module_files(files)?;
    serialize(&adapter::check_program(source, &files))
}

/// Execute with pre-supplied input and optional in-memory module sources.
/// Language errors are ordinary result objects, including any prior output.
/// Only boundary/serialization errors throw a JavaScript exception.
#[wasm_bindgen]
pub fn execute(
    source: &str,
    input: &str,
    files: Option<JsModuleFiles>,
) -> Result<JsExecutionResult, JsValue> {
    let files = module_files(files)?;
    serialize(&adapter::execute_program(source, input, &files))
}

/// Keep this crate's version in sync with the root Quix package on releases.
#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}
