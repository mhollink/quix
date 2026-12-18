use quix::{check, run, Phase};

const FACTORIAL: &str = include_str!("../examples/factorial.qx");

fn program(declaration: &str, procedure: &str, header: &str, body: &[&str]) -> String {
    let mut lines = vec![
        "IDENTIFICATION DIVISION;",
        "PROGRAM-ID. Test;",
        "DECLARATION DIVISION;",
        declaration,
        "PROCEDURE DIVISION;",
        procedure,
        "    EXIT PROGRAM WITH 0;",
        header,
    ];
    lines.extend(body);
    lines.extend(["END FUNCTION f;", "END PROGRAM Test;"]);
    lines
        .iter()
        .enumerate()
        .map(|(i, line)| format!("{:06} {line}\n", (i + 1) * 10))
        .collect::<Vec<_>>()
        .concat()
}

#[test]
fn recursion_and_forward_declarations() {
    assert_eq!(run(FACTORIAL).unwrap().output, "120\n");
    let source = program(
        "  DECLARE FUNCTION f(INTEGER, STRING) RETURNS STRING;",
        "    DISPLAY f(2, \"x\");",
        "FUNCTION f($n : INTEGER, $s : STRING) RETURNS STRING;",
        &["    RETURN $s . $n;"],
    );
    assert_eq!(run(&source).unwrap().output, "x2\n");
}

#[test]
fn declarations_must_match_definitions() {
    for source in [
        FACTORIAL.replace(
            "DECLARE FUNCTION factorial(INTEGER)",
            "DECLARE FUNCTION factorial(STRING)",
        ),
        FACTORIAL.replace("DECLARE FUNCTION factorial", "DECLARE FUNCTION other"),
        FACTORIAL.replace("END FUNCTION factorial;", "END FUNCTION Factorial;"),
        FACTORIAL.replace(
            "000040   DECLARE FUNCTION factorial(INTEGER) RETURNS INTEGER;\n",
            "",
        ),
    ] {
        assert_eq!(check(&source).unwrap_err().phase, Phase::Parser);
    }
}

#[test]
fn functions_are_case_sensitive_and_arguments_are_checked() {
    for statement in [
        "    DISPLAY F(1);",
        "    DISPLAY f();",
        "    DISPLAY f(\"a\");",
    ] {
        let source = program(
            "  DECLARE FUNCTION f(INTEGER) RETURNS INTEGER;",
            statement,
            "FUNCTION f($n : INTEGER) RETURNS INTEGER;",
            &["    RETURN $n;"],
        );
        assert_eq!(run(&source).unwrap_err().phase, Phase::Runtime);
    }
}

#[test]
fn missing_or_wrong_return_value_is_an_error() {
    for statement in ["    DISPLAY 1;", "    RETURN \"wrong\";"] {
        let source = program(
            "  DECLARE FUNCTION f() RETURNS INTEGER;",
            "    DISPLAY f();",
            "FUNCTION f() RETURNS INTEGER;",
            &[statement],
        );
        assert_eq!(run(&source).unwrap_err().phase, Phase::Runtime);
    }
}

#[test]
fn recursion_has_a_safe_limit() {
    let source = program(
        "  DECLARE FUNCTION f() RETURNS INTEGER;",
        "    DISPLAY f();",
        "FUNCTION f() RETURNS INTEGER;",
        &["    RETURN f();"],
    );
    assert!(run(&source).unwrap_err().message.contains("call depth"));
}

#[test]
fn return_is_not_allowed_in_main_and_exit_is_not_allowed_in_function() {
    assert_eq!(
        check(&FACTORIAL.replace("DISPLAY factorial($number);", "RETURN 1;"))
            .unwrap_err()
            .phase,
        Phase::Parser
    );
    assert_eq!(
        check(&FACTORIAL.replace("RETURN 1;", "EXIT PROGRAM WITH 0;"))
            .unwrap_err()
            .phase,
        Phase::Parser
    );
}

#[test]
fn functions_cannot_read_caller_variables() {
    let source = FACTORIAL.replace("RETURN 1;", "RETURN $number;");
    assert_eq!(run(&source).unwrap_err().phase, Phase::Runtime);
}
