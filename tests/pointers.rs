use quix::{check, run, Phase};

fn source(lines: &[&str]) -> String {
    lines
        .iter()
        .enumerate()
        .map(|(i, line)| {
            let line = format!("{:06} {line}\n", (i + 1) * 10);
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

fn function_program(prototype: &str, procedure: &[&str], header: &str, body: &[&str]) -> String {
    let mut lines = vec![
        "IDENTIFICATION DIVISION;",
        "PROGRAM-ID. Test;",
        "DECLARATION DIVISION;",
        prototype,
        "PROCEDURE DIVISION;",
    ];
    lines.extend(procedure);
    lines.extend(["    EXIT PROGRAM WITH 0;", header]);
    lines.extend(body);
    lines.extend(["END FUNCTION f;", "END PROGRAM Test;"]);
    source(&lines)
}

#[test]
fn documented_examples() {
    assert_eq!(
        run(include_str!("../examples/pointers.qx")).unwrap().output,
        "42\nNULL\n"
    );
    assert_eq!(
        run(include_str!("../examples/parameters.qx"))
            .unwrap()
            .output,
        "1\nafter\n[9, 2]\n"
    );
}

#[test]
fn pointers_compare_by_identity_and_can_be_reassigned() {
    let input = program(&[
        "    LET $a : INTEGER = 3;",
        "    LET $b : INTEGER = 3;",
        "    LET $p : POINTER TO INTEGER = &$a;",
        "    DISPLAY $p == &$a;",
        "    DISPLAY $p == &$b;",
        "    SET $p TO &$b;",
        "    SET *$p TO 4;",
        "    DISPLAY $a;",
        "    DISPLAY $b;",
        "    DISPLAY &*$p == &$b;",
        "    DISPLAY NULL(INTEGER) == NULL(INTEGER);",
    ]);
    assert_eq!(run(&input).unwrap().output, "YES\nNO\n3\n4\nYES\nYES\n");
}

#[test]
fn pointers_to_pointers_and_arrays() {
    let input = program(&[
        "    LET $a : INTEGER = 1;",
        "    LET $p : POINTER TO INTEGER = &$a;",
        "    LET $pp : POINTER TO POINTER TO INTEGER = &$p;",
        "    SET **$pp TO 42;",
        "    DISPLAY *$p;",
        "    LET $xs : ARRAY OF INTEGER = [INTEGER: 3];",
        "    LET $ap : POINTER TO ARRAY OF INTEGER = &$xs;",
        "    SET (*$ap)[0] TO 9;",
        "    DISPLAY (*$ap)[0];",
    ]);
    assert_eq!(run(&input).unwrap().output, "42\n9\n");
}

#[test]
fn scope_exit_invalidates_non_owning_pointer() {
    let mut body = vec![
        "    LET $p : POINTER TO INTEGER = NULL(INTEGER);",
        "    IF YES THEN;",
        "        LET $local : INTEGER = 9;",
        "        SET $p TO &$local;",
        "    END IF;",
        "    DISPLAY $p;",
    ];
    assert_eq!(run(&program(&body)).unwrap().output, "DANGLING\n");
    body.push("    DISPLAY *$p;");
    let error = run(&program(&body)).unwrap_err();
    assert_eq!(error.phase, Phase::Runtime);
    assert!(error.message.contains("dangling"));
}

#[test]
fn returning_address_of_local_does_not_extend_its_lifetime() {
    let input = function_program(
        "  DECLARE FUNCTION f() RETURNS POINTER TO INTEGER;",
        &["    LET $p : POINTER TO INTEGER = f();", "    DISPLAY $p;"],
        "FUNCTION f() RETURNS POINTER TO INTEGER;",
        &["    LET $local : INTEGER = 1;", "    RETURN &$local;"],
    );
    assert_eq!(run(&input).unwrap().output, "DANGLING\n");
}

#[test]
fn bad_pointer_operations_are_language_errors() {
    for statement in [
        "    DISPLAY *5;",
        "    DISPLAY *NULL(INTEGER);",
        "    LET $p : POINTER TO STRING = NULL(INTEGER);",
        "    SET *NULL(INTEGER) TO 8;",
    ] {
        let input = program(&[statement]);
        assert_eq!(run(&input).unwrap_err().phase, Phase::Runtime);
    }
    for statement in [
        "    DISPLAY &1;",
        "    SET 1 TO 2;",
        "    DISPLAY &[INTEGER: 1][0];",
    ] {
        assert_eq!(
            check(&program(&[statement])).unwrap_err().phase,
            Phase::Parser
        );
    }
}

#[test]
fn explicit_reference_parameter_aliases_caller_and_exposes_its_address() {
    let input = function_program(
        "  DECLARE FUNCTION f(INTEGER BY REFERENCE) RETURNS INTEGER;",
        &[
            "    LET $n : INTEGER = 1;",
            "    DISPLAY f($n);",
            "    DISPLAY $n;",
        ],
        "FUNCTION f($x : INTEGER BY REFERENCE) RETURNS INTEGER;",
        &[
            "    LET $p : POINTER TO INTEGER = &$x;",
            "    SET *$p TO 42;",
            "    RETURN $x;",
        ],
    );
    assert_eq!(run(&input).unwrap().output, "42\n42\n");
}

#[test]
fn explicit_reference_accepts_dereference_but_not_temporary() {
    let prototype = "  DECLARE FUNCTION f(INTEGER BY REFERENCE) RETURNS INTEGER;";
    let header = "FUNCTION f($x : INTEGER BY REFERENCE) RETURNS INTEGER;";
    let body = ["    SET $x TO 7;", "    RETURN $x;"];
    let input = function_program(
        prototype,
        &[
            "    LET $n : INTEGER = 1;",
            "    LET $p : POINTER TO INTEGER = &$n;",
            "    DISPLAY f(*$p);",
            "    DISPLAY $n;",
        ],
        header,
        &body,
    );
    assert_eq!(run(&input).unwrap().output, "7\n7\n");
    let input = function_program(prototype, &["    DISPLAY f(1 + 2);"], header, &body);
    assert!(run(&input).unwrap_err().message.contains("addressable"));
}

#[test]
fn strings_alias_lvalues_but_use_temporary_storage_for_expressions() {
    let input = function_program(
        "  DECLARE FUNCTION f(STRING) RETURNS STRING;",
        &[
            "    LET $s : STRING = \"original\";",
            "    DISPLAY f($s);",
            "    DISPLAY $s;",
            "    DISPLAY f(\"literal\");",
            "    DISPLAY f($s . \"!\" );",
            "    DISPLAY $s;",
        ],
        "FUNCTION f($s : STRING) RETURNS STRING;",
        &["    SET $s TO $s . \"?\";", "    RETURN $s;"],
    );
    assert_eq!(
        run(&input).unwrap().output,
        "original?\noriginal?\nliteral?\noriginal?!?\noriginal?\n"
    );
}

#[test]
fn explicit_value_string_and_prototype_mode_checks() {
    let prototype = "  DECLARE FUNCTION f(STRING BY VALUE) RETURNS STRING;";
    let header = "FUNCTION f($s : STRING BY VALUE) RETURNS STRING;";
    let procedure = [
        "    LET $s : STRING = \"a\";",
        "    DISPLAY f($s);",
        "    DISPLAY $s;",
    ];
    let body = ["    SET $s TO \"b\";", "    RETURN $s;"];
    assert_eq!(
        run(&function_program(prototype, &procedure, header, &body))
            .unwrap()
            .output,
        "b\na\n"
    );
    assert_eq!(
        check(&function_program(
            prototype,
            &procedure,
            "FUNCTION f($s : STRING) RETURNS STRING;",
            &body
        ))
        .unwrap_err()
        .phase,
        Phase::Parser
    );
}

#[test]
fn reference_requires_exact_binding_type() {
    let input = function_program(
        "  DECLARE FUNCTION f(INTEGER BY REFERENCE) RETURNS INTEGER;",
        &["    LET $s : STRING = \"7\";", "    DISPLAY f($s);"],
        "FUNCTION f($x : INTEGER BY REFERENCE) RETURNS INTEGER;",
        &["    RETURN $x;"],
    );
    assert_eq!(run(&input).unwrap_err().phase, Phase::Runtime);
}

#[test]
fn returning_address_of_reference_parameter_keeps_caller_identity() {
    let input = function_program(
        "  DECLARE FUNCTION f(INTEGER BY REF) RETURNS POINTER TO INTEGER;",
        &[
            "    LET $n : INTEGER = 1;",
            "    LET $p : POINTER TO INTEGER = f($n);",
            "    SET *$p TO 8;",
            "    DISPLAY $n;",
        ],
        "FUNCTION f($x : INTEGER BY REF) RETURNS POINTER TO INTEGER;",
        &["    RETURN &$x;"],
    );
    assert_eq!(run(&input).unwrap().output, "8\n");
}
