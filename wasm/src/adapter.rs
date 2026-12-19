//! Translate the interpreter's native API into plain, serializable results.
//! This layer is independent of JavaScript and can be unit-tested with Cargo.

use quix::{Error, Phase};
use serde::Serialize;
use std::collections::BTreeMap;
use std::io::Cursor;

/// The browser supplies a virtual collection of header and module files.
/// No filesystem operations, HTTP requests or implicit module discovery occur.
pub(crate) type ModuleFiles = BTreeMap<String, String>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) enum DiagnosticPhase {
    Layout,
    Lexer,
    Parser,
    Link,
    Runtime,
    Exception,
}

impl From<Phase> for DiagnosticPhase {
    fn from(phase: Phase) -> Self {
        // An exhaustive match ensures that a new interpreter error phase
        // cannot silently disappear from the JavaScript API.
        match phase {
            Phase::Layout => Self::Layout,
            Phase::Lexer => Self::Lexer,
            Phase::Parser => Self::Parser,
            Phase::Link => Self::Link,
            Phase::Runtime => Self::Runtime,
            Phase::Exception => Self::Exception,
        }
    }
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Diagnostic {
    pub phase: DiagnosticPhase,
    pub message: String,
    pub physical_line: usize,
    pub line_number: Option<u32>,
    pub hexadecimal_line_number: Option<String>,
    pub source_file: Option<String>,
    pub formatted: String,
}

impl From<Error> for Diagnostic {
    fn from(error: Error) -> Self {
        // Keep the structured coordinates and use the core Display format.
        // The browser reports the same intentionally terse diagnostic as the CLI.
        let formatted = error.to_string();
        Self {
            phase: error.phase.into(),
            message: error.message,
            physical_line: error.location.physical_line,
            line_number: error.location.line_number,
            hexadecimal_line_number: error
                .location
                .line_number
                .map(|number| format!("0x{number:X}")),
            source_file: error.source_file,
            formatted,
        }
    }
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub(crate) struct CheckResult {
    pub ok: bool,
    pub error: Option<Diagnostic>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ExecutionResult {
    pub ok: bool,
    pub output: String,
    pub exit_code: Option<u8>,
    pub error: Option<Diagnostic>,
}

fn load(files: &ModuleFiles, filename: &str) -> Result<String, String> {
    // Module names are already validated by Quix's parser. The lookup is
    // case-sensitive and exact, just like loading files for the native CLI.
    files
        .get(filename)
        .cloned()
        .ok_or_else(|| format!("{filename} was not provided"))
}

pub(crate) fn check_program(source: &str, files: &ModuleFiles) -> CheckResult {
    match quix::check_with_loader(source, |filename| load(files, filename)) {
        Ok(()) => CheckResult {
            ok: true,
            error: None,
        },
        Err(error) => CheckResult {
            ok: false,
            error: Some(error.into()),
        },
    }
}

pub(crate) fn execute_program(source: &str, input: &str, files: &ModuleFiles) -> ExecutionResult {
    // The v0.9 stream API is also the browser's I/O boundary. Cursor reads
    // pre-supplied UTF-8 input; Vec records output in execution order.
    let mut reader = Cursor::new(input.as_bytes());
    let mut writer = Vec::new();
    let result = quix::run_with_loader_and_io(
        source,
        |filename| load(files, filename),
        &mut reader,
        &mut writer,
    );

    // DISPLAY writes only UTF-8, and a Vec never partially fails a write.
    // Preserve output even if the program failed after displaying it.
    let output = String::from_utf8(writer).expect("Quix output is UTF-8");

    match result {
        Ok(code) => ExecutionResult {
            ok: true,
            output,
            exit_code: Some(code),
            error: None,
        },
        Err(error) => ExecutionResult {
            ok: false,
            output,
            exit_code: None,
            error: Some(error.into()),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HELLO: &str = include_str!("../../examples/hello.qx");
    const INPUT: &str = include_str!("../../examples/input.qx");
    const MODULES: &str = include_str!("../../examples/modules.qx");
    const HEADER: &str = include_str!("../../examples/Math.qxh");
    const MODULE: &str = include_str!("../../examples/Math.qxm");
    const EXCEPTIONS: &str = include_str!("../../examples/exceptions.qx");

    fn files() -> ModuleFiles {
        ModuleFiles::from([
            ("Math.qxh".to_owned(), HEADER.to_owned()),
            ("Math.qxm".to_owned(), MODULE.to_owned()),
        ])
    }

    #[test]
    fn native_and_web_results_match_for_existing_example() {
        let native = quix::run(HELLO).unwrap();
        let web = execute_program(HELLO, "", &ModuleFiles::new());
        assert_eq!(web.output, native.output);
        assert_eq!(web.exit_code, Some(native.exit_code));
        assert!(web.ok);
        assert!(web.error.is_none());
    }

    #[test]
    fn check_does_not_execute_or_require_input() {
        let result = check_program(INPUT, &ModuleFiles::new());
        assert!(result.ok);
        assert!(result.error.is_none());

        // A runtime error is valid syntax, so the checker does not reject it.
        let program = HELLO.replace("DISPLAY \"Hello\" . \" World!\";", "DISPLAY 1 ÷ 0;");
        assert!(check_program(&program, &ModuleFiles::new()).ok);
    }

    #[test]
    fn input_is_utf8_and_execution_state_is_fresh_each_time() {
        let files = ModuleFiles::new();
        for name in ["Marcel", "Zoë"] {
            let result = execute_program(INPUT, &format!("{name}\n"), &files);
            assert!(result.ok);
            assert_eq!(
                result.output,
                format!("What is your name?\nHello, {name}!\n")
            );
        }
    }

    #[test]
    fn eof_returns_partial_output_and_structured_error() {
        let result = execute_program(INPUT, "", &ModuleFiles::new());
        assert!(!result.ok);
        assert_eq!(result.exit_code, None);
        assert_eq!(result.output, "What is your name?\n");
        let error = result.error.unwrap();
        assert_eq!(error.phase, DiagnosticPhase::Runtime);
        assert_eq!(error.physical_line, 6);
        assert_eq!(error.line_number, Some(60));
        assert_eq!(error.hexadecimal_line_number.as_deref(), Some("0x3C"));
        assert_eq!(error.source_file, None);
        assert!(error.message.contains("end of input"));
        assert_eq!(
            error.formatted,
            "Error at 0x3C: ACCEPT INPUT reached end of input"
        );
    }

    #[test]
    fn nonzero_exit_codes_are_successful_program_completion() {
        let source = HELLO.replace("EXIT PROGRAM WITH 0;", "EXIT PROGRAM WITH 42;");
        let result = execute_program(&source, "", &ModuleFiles::new());
        assert!(result.ok);
        assert_eq!(result.exit_code, Some(42));
        assert!(result.error.is_none());
    }

    #[test]
    fn exceptions_can_be_handled_and_output_is_not_rolled_back() {
        let native = quix::run(EXCEPTIONS).unwrap();
        let result = execute_program(EXCEPTIONS, "", &ModuleFiles::new());
        assert_eq!(result.output, native.output);
        assert!(result.ok);
    }

    #[test]
    fn module_loading_is_virtual_and_preserves_native_behavior() {
        let files = files();
        let native = quix::run_with_loader(MODULES, |filename| load(&files, filename)).unwrap();
        let result = execute_program(MODULES, "", &files);
        assert!(check_program(MODULES, &files).ok);
        assert_eq!(result.output, native.output);
        assert_eq!(result.exit_code, Some(native.exit_code));
        assert!(result.ok);
    }

    #[test]
    fn missing_header_or_module_is_a_link_error() {
        let mut files = files();
        files.remove("Math.qxm");
        let result = execute_program(MODULES, "", &files);
        assert!(!result.ok);
        assert!(result.output.is_empty());
        let error = result.error.unwrap();
        assert_eq!(error.phase, DiagnosticPhase::Link);
        assert_eq!(error.line_number, Some(30));
        assert!(error.message.contains("Math.qxm"));

        // A module file is case-sensitive, regardless of the host filesystem.
        files.remove("Math.qxh");
        files.insert("math.qxh".to_owned(), HEADER.to_owned());
        let error = check_program(MODULES, &files).error.unwrap();
        assert_eq!(error.phase, DiagnosticPhase::Link);
        assert!(error.message.contains("Math.qxh"));
    }

    #[test]
    fn linked_module_errors_keep_the_original_filename_and_line() {
        let mut files = files();
        files.insert(
            "Math.qxm".to_owned(),
            MODULE.replace("$value × 2", "$value ÷ 0"),
        );
        let error = execute_program(MODULES, "", &files).error.unwrap();
        assert_eq!(error.phase, DiagnosticPhase::Runtime);
        assert_eq!(error.source_file.as_deref(), Some("Math.qxm"));
        assert_eq!(error.line_number, Some(30));
        assert_eq!(error.hexadecimal_line_number.as_deref(), Some("0x1E"));
        assert_eq!(error.formatted, "Error at 0x1E: division by zero");
    }

    #[test]
    fn malformed_sources_do_not_execute_and_return_the_same_check_error() {
        let source = HELLO.replace("EXIT PROGRAM WITH 0;", "EXIT PROGRAM WITH;");
        let files = ModuleFiles::new();
        let checked = check_program(&source, &files);
        let executed = execute_program(&source, "", &files);
        assert!(!checked.ok);
        assert!(!executed.ok);
        assert!(executed.output.is_empty());
        assert_eq!(checked.error, executed.error);
        assert_eq!(checked.error.unwrap().phase, DiagnosticPhase::Parser);
    }

    #[test]
    fn layout_diagnostics_can_lack_a_numbered_line() {
        let checked = check_program("not a numbered line\n", &ModuleFiles::new());
        let error = checked.error.unwrap();
        assert_eq!(error.phase, DiagnosticPhase::Layout);
        assert_eq!(error.physical_line, 1);
        assert_eq!(error.line_number, None);
        assert_eq!(error.hexadecimal_line_number, None);
        assert_eq!(
            error.formatted,
            "Error: expected six decimal line-number digits"
        );
    }
}
