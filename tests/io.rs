use quix::{check, run, run_with_io, run_with_loader_and_io, Phase};
use std::io::{self, BufReader, Cursor, Read, Write};

fn source(lines: &[&str]) -> String {
    lines
        .iter()
        .enumerate()
        .map(|(index, line)| {
            let line = format!("{:06} {line}\n", (index + 1) * 10);
            assert!(line.trim_end().chars().count() <= 72, "{line}");
            line
        })
        .collect::<Vec<_>>()
        .concat()
}

fn program(body: &[&str]) -> String {
    let mut lines = vec![
        "IDENTIFICATION DIVISION;",
        "PROGRAM-ID. Test;",
        "PROCEDURE DIVISION;",
    ];
    lines.extend(body);
    lines.extend(["    EXIT PROGRAM WITH 0;", "END PROGRAM Test;"]);
    source(&lines)
}

fn execute(source: &str, input: &str) -> (u8, String) {
    let mut input = Cursor::new(input.as_bytes());
    let mut output = Vec::new();
    let code = run_with_io(source, &mut input, &mut output).unwrap();
    (code, String::from_utf8(output).unwrap())
}

#[test]
fn greeting_example_reads_one_line_and_prints_a_response() {
    let example = include_str!("../examples/input.qx");
    check(example).unwrap();
    assert_eq!(
        execute(example, "Marcel\n"),
        (0, "What is your name?\nHello, Marcel!\n".to_owned())
    );
}

#[test]
fn permit_example_reads_all_three_scalar_types() {
    let example = include_str!("../examples/permit.qx");
    check(example).unwrap();
    assert_eq!(
        execute(example, "Marcel\n3\nPERHAPS\n").1,
        concat!(
            "Form 72-B: Application for a permit.\n",
            "Applicant name:\n",
            "Number of copies:\n",
            "Approved? YES, NO or PERHAPS:\n",
            "A committee will be formed.\n",
            "Pages to file: 6\n",
            "Paperwork complete.\n",
        )
    );
    let (_, output) = execute(example, "Marcel\nnot-a-number\n");
    assert!(output.contains("Invalid application: ACCEPT INPUT expected"));
    assert!(output.ends_with("Paperwork complete.\n"));
}

#[test]
fn text_preserves_unicode_spaces_blank_lines_and_long_input() {
    let input = program(&[
        "    LET $text : STRING = \"old\";",
        "    ACCEPT INPUT INTO $TEXT;",
        "    DISPLAY \"[\" . $text . \"]\";",
        "    ACCEPT INPUT INTO $text;",
        "    DISPLAY \"[\" . $text . \"]\";",
        "    ACCEPT INPUT INTO $text;",
        "    DISPLAY LENGTH($text);",
    ]);
    let data = format!("  café ×  \r\n\r\n{}", "x".repeat(90));
    assert_eq!(execute(&input, &data).1, "[  café ×  ]\n[]\n90\n");
}

#[test]
fn integer_and_boolean_input_are_exact_and_support_limits() {
    let input = program(&[
        "    LET $n : INTEGER = 0;",
        "    LET $b : BOOLEAN = NO;",
        "    ACCEPT INPUT INTO $n;",
        "    DISPLAY $n;",
        "    ACCEPT INPUT INTO $n;",
        "    DISPLAY $n;",
        "    ACCEPT INPUT INTO $n;",
        "    DISPLAY $n;",
        "    ACCEPT INPUT INTO $b;",
        "    DISPLAY $b;",
        "    ACCEPT INPUT INTO $b;",
        "    DISPLAY $b;",
        "    ACCEPT INPUT INTO $b;",
        "    DISPLAY $b;",
    ]);
    assert_eq!(
        execute(
            &input,
            "-9223372036854775808\n9223372036854775807\n+3\nYES\nNO\nPERHAPS"
        )
        .1,
        "-9223372036854775808\n9223372036854775807\n3\nYES\nNO\nPERHAPS\n"
    );
}

#[test]
fn invalid_integer_input_is_consumed_but_the_binding_is_unchanged() {
    let input = program(&[
        "    LET $n : INTEGER = 21;",
        "    ATTEMPT;",
        "        ACCEPT INPUT INTO $n;",
        "    CATCH RUNTIME INTO $fault;",
        "        DISPLAY $n;",
        "        DISPLAY PHASE($fault);",
        "    FINALLY;",
        "    END ATTEMPT;",
        "    ACCEPT INPUT INTO $n;",
        "    DISPLAY $n;",
    ]);
    for invalid in ["", " 42", "42 ", "3.14", "1_000", "9223372036854775808"] {
        let data = format!("{invalid}\n42\n");
        assert_eq!(execute(&input, &data).1, "21\nRUNTIME\n42\n");
    }
}

#[test]
fn invalid_boolean_input_is_case_sensitive() {
    let input = program(&["    LET $b : BOOLEAN = YES;", "    ACCEPT INPUT INTO $b;"]);
    for invalid in ["yes\n", "TRUE\n", "PERHAPS \n", "\n"] {
        let mut reader = Cursor::new(invalid.as_bytes());
        let error = run_with_io(&input, &mut reader, &mut Vec::new()).unwrap_err();
        assert_eq!(error.phase, Phase::Runtime);
        assert_eq!(error.location.line_number, Some(50));
        assert!(error.message.contains("YES, NO or PERHAPS"));
    }
}

#[test]
fn eof_is_distinct_from_blank_input_and_catchable() {
    let input = program(&[
        "    LET $text : STRING = \"old\";",
        "    ACCEPT INPUT INTO $text;",
        "    DISPLAY LENGTH($text);",
        "    ATTEMPT;",
        "        ACCEPT INPUT INTO $text;",
        "    CATCH RUNTIME INTO $fault;",
        "        DISPLAY MESSAGE($fault);",
        "    FINALLY;",
        "    END ATTEMPT;",
    ]);
    assert_eq!(
        execute(&input, "\n").1,
        "0\nACCEPT INPUT reached end of input\n"
    );
    assert!(run(&input).unwrap_err().message.contains("end of input"));
}

#[test]
fn invalid_destinations_do_not_consume_a_line() {
    let input = program(&[
        "    LET $a : ARRAY OF INTEGER = [INTEGER:];",
        "    LET $p : POINTER TO INTEGER = NULL(INTEGER);",
        "    LET $s : STRING = \"\";",
        "    ATTEMPT;",
        "        ACCEPT INPUT INTO $missing;",
        "    CATCH RUNTIME INTO $e;",
        "    FINALLY;",
        "    END ATTEMPT;",
        "    ATTEMPT;",
        "        ACCEPT INPUT INTO $a;",
        "    CATCH RUNTIME INTO $e;",
        "    FINALLY;",
        "    END ATTEMPT;",
        "    ATTEMPT;",
        "        ACCEPT INPUT INTO $p;",
        "    CATCH RUNTIME INTO $e;",
        "        ACCEPT INPUT INTO $e;",
        "    FINALLY;",
        "    END ATTEMPT;",
    ]);
    let mut reader = Cursor::new(b"untouched\n");
    let error = run_with_io(&input, &mut reader, &mut Vec::new()).unwrap_err();
    assert_eq!(error.phase, Phase::Runtime);
    assert!(error.message.contains("INTEGER, STRING or BOOLEAN"));
    assert_eq!(reader.position(), 0);

    let input = program(&[
        "    LET $a : ARRAY OF INTEGER = [INTEGER:];",
        "    LET $s : STRING = \"\";",
        "    ATTEMPT;",
        "        ACCEPT INPUT INTO $a;",
        "    CATCH RUNTIME INTO $e;",
        "        ACCEPT INPUT INTO $s;",
        "    FINALLY;",
        "    END ATTEMPT;",
        "    DISPLAY $s;",
    ]);
    assert_eq!(execute(&input, "untouched\n").1, "untouched\n");
}

#[test]
fn accept_updates_existing_reference_parameter_and_pointer_target() {
    let input = source(&[
        "IDENTIFICATION DIVISION;",
        "PROGRAM-ID. Test;",
        "DECLARATION DIVISION;",
        "  DECLARE FUNCTION fill(INTEGER BY REF) RETURNS INTEGER;",
        "PROCEDURE DIVISION;",
        "    LET $n : INTEGER = 0;",
        "    LET $p : POINTER TO INTEGER = &$n;",
        "    DISPLAY fill($n);",
        "    DISPLAY *$p;",
        "    EXIT PROGRAM WITH 0;",
        "FUNCTION fill($n : INTEGER BY REF) RETURNS INTEGER;",
        "    ACCEPT INPUT INTO $n;",
        "    RETURN $n;",
        "END FUNCTION fill;",
        "END PROGRAM Test;",
    ]);
    assert_eq!(execute(&input, "42\n").1, "42\n42\n");
}

#[test]
fn accept_supported_in_inline_match_arms_and_nested_scopes() {
    let input = program(&[
        "    LET $s : STRING = \"\";",
        "    MATCH YES WITH;",
        "        | YES => ACCEPT INPUT INTO $s;",
        "        | _ => DISPLAY \"wrong\";",
        "    END MATCH;",
        "    DISPLAY $s;",
    ]);
    assert_eq!(execute(&input, "selected\n").1, "selected\n");
}

#[test]
fn module_and_caller_share_the_same_streams_and_error_location() {
    let main = source(&[
        "IDENTIFICATION DIVISION;",
        "PROGRAM-ID. Test;",
        "INCLUDE \"Input.qxh\";",
        "PROCEDURE DIVISION;",
        "    DISPLAY Input::number();",
        "    LET $s : STRING = \"\";",
        "    ACCEPT INPUT INTO $s;",
        "    DISPLAY $s;",
        "    EXIT PROGRAM WITH 0;",
        "END PROGRAM Test;",
    ]);
    let header = source(&[
        "HEADER-ID. Input;",
        "DECLARATION DIVISION;",
        "  DECLARE FUNCTION number() RETURNS INTEGER;",
        "END HEADER Input;",
    ]);
    let module = source(&[
        "MODULE-ID. Input;",
        "FUNCTION number() RETURNS INTEGER;",
        "    LET $n : INTEGER = 0;",
        "    DISPLAY \"Number:\";",
        "    ACCEPT INPUT INTO $n;",
        "    RETURN $n;",
        "END FUNCTION number;",
        "END MODULE Input;",
    ]);
    let loader = |file: &str| match file {
        "Input.qxh" => Ok(header.clone()),
        "Input.qxm" => Ok(module.clone()),
        _ => Err("missing file".to_owned()),
    };
    let mut reader = Cursor::new(b"42\nnext\n");
    let mut output = Vec::new();
    assert_eq!(
        run_with_loader_and_io(&main, &loader, &mut reader, &mut output).unwrap(),
        0
    );
    assert_eq!(output.as_slice(), b"Number:\n42\nnext\n");
    let error = run_with_loader_and_io(
        &main,
        loader,
        &mut Cursor::new(b"invalid\n"),
        &mut Vec::new(),
    )
    .unwrap_err();
    assert_eq!(error.phase, Phase::Runtime);
    assert_eq!(error.source_file.as_deref(), Some("Input.qxm"));
    assert_eq!(error.location.line_number, Some(50));
}

#[test]
fn invalid_accept_syntax_and_link_failures_do_not_touch_io() {
    for statement in [
        "    ACCEPT INTO $s;",
        "    ACCEPT INPUT $s;",
        "    ACCEPT INPUT INTO 42;",
        "    ACCEPT INPUT INTO *$p;",
        "    ACCEPT INPUT INTO $a[0];",
        "    ACCEPT INPUT FROM TERMINAL INTO $s;",
        "    ACCEPT INPUT INTO $s",
    ] {
        let input = program(&["    DISPLAY \"must not appear\";", statement]);
        let mut reader = Cursor::new(b"untouched\n");
        let mut output = Vec::new();
        let error = run_with_io(&input, &mut reader, &mut output).unwrap_err();
        assert_eq!(error.phase, Phase::Parser);
        assert_eq!(reader.position(), 0);
        assert!(output.is_empty());
    }
    let input = program(&["    DISPLAY \"not executed\";"]).replace(
        "000030 PROCEDURE",
        "000025 INCLUDE \"Missing.qxh\";\n000030 PROCEDURE",
    );
    let mut reader = Cursor::new(b"untouched\n");
    let mut output = Vec::new();
    assert_eq!(
        run_with_io(&input, &mut reader, &mut output)
            .unwrap_err()
            .phase,
        Phase::Link
    );
    assert_eq!(reader.position(), 0);
    assert!(output.is_empty());
}

#[test]
fn streaming_output_survives_uncaught_errors_but_legacy_run_returns_error() {
    let input = program(&["    DISPLAY \"filed\";", "    DISPLAY 1 ÷ 0;"]);
    let mut output = Vec::new();
    let error = run_with_io(&input, &mut io::empty(), &mut output).unwrap_err();
    assert_eq!(error.phase, Phase::Runtime);
    assert_eq!(output.as_slice(), b"filed\n");
    assert!(run(&input).is_err());
    let input =
        program(&["    DISPLAY \"ok\";"]).replace("EXIT PROGRAM WITH 0;", "EXIT PROGRAM WITH 7;");
    assert_eq!(execute(&input, ""), (7, "ok\n".to_owned()));
    assert_eq!(run(&input).unwrap().exit_code, 7);
}

struct BrokenReader;

impl Read for BrokenReader {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::other("simulated input failure"))
    }
}

#[test]
fn invalid_utf8_and_host_read_failures_are_runtime_diagnostics() {
    let input = program(&["    LET $s : STRING = \"\";", "    ACCEPT INPUT INTO $s;"]);
    let error =
        run_with_io(&input, &mut BufReader::new(BrokenReader), &mut Vec::new()).unwrap_err();
    assert_eq!(error.phase, Phase::Runtime);
    assert!(error.message.contains("simulated input failure"));
    let error = run_with_io(&input, &mut Cursor::new([0xff, b'\n']), &mut Vec::new()).unwrap_err();
    assert_eq!(error.location.line_number, Some(50));
    assert!(error.message.contains("ACCEPT INPUT read failed"));
}

#[derive(Default)]
struct ObservedWriter {
    bytes: Vec<u8>,
    flushes: usize,
    fail_first_flush: bool,
}

impl Write for ObservedWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.flushes += 1;
        if self.fail_first_flush && self.flushes == 1 {
            Err(io::Error::other("simulated flush failure"))
        } else {
            Ok(())
        }
    }
}

#[test]
fn display_flushes_every_statement_and_flush_failure_is_catchable() {
    let input = program(&[
        "    ATTEMPT;",
        "        DISPLAY \"before\";",
        "    CATCH RUNTIME INTO $e;",
        "        DISPLAY PHASE($e);",
        "    FINALLY;",
        "        DISPLAY \"after\";",
        "    END ATTEMPT;",
    ]);
    let mut output = ObservedWriter::default();
    run_with_io(&input, &mut io::empty(), &mut output).unwrap();
    assert_eq!(output.bytes.as_slice(), b"before\nafter\n");
    assert_eq!(output.flushes, 2);

    let mut output = ObservedWriter {
        fail_first_flush: true,
        ..ObservedWriter::default()
    };
    run_with_io(&input, &mut io::empty(), &mut output).unwrap();
    assert_eq!(output.bytes.as_slice(), b"before\nRUNTIME\nafter\n");
    assert_eq!(output.flushes, 3);
}

struct BrokenWriter;

impl Write for BrokenWriter {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::Error::other("simulated write failure"))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn host_write_failure_preserves_statement_location() {
    let input = program(&["    DISPLAY \"not written\";"]);
    let error = run_with_io(&input, &mut io::empty(), &mut BrokenWriter).unwrap_err();
    assert_eq!(error.phase, Phase::Runtime);
    assert_eq!(error.location.line_number, Some(40));
    assert!(error.message.contains("simulated write failure"));
}
