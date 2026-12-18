use quix::{check, run, Phase};

fn program(body: &[&str]) -> String {
    let mut lines = vec![
        "IDENTIFICATION DIVISION;",
        "PROGRAM-ID. Test;",
        "PROCEDURE DIVISION;",
    ];
    lines.extend(body);
    lines.extend(["    EXIT PROGRAM WITH 0;", "END PROGRAM Test;"]);
    lines
        .iter()
        .enumerate()
        .map(|(i, line)| format!("{:06} {line}\n", (i + 1) * 10))
        .collect::<Vec<_>>()
        .concat()
}

#[test]
fn fizzbuzz_match_equals_conditional_version() {
    let expected = run(include_str!("../examples/fizzbuzz.qx")).unwrap();
    let actual = run(include_str!("../examples/fizzbuzz-match.qx")).unwrap();
    assert_eq!(expected, actual);
}

#[test]
fn first_match_wins_and_pattern_bindings_are_scoped() {
    let source = program(&[
        "    LET $n : INTEGER = 99;",
        "    MATCH [INTEGER: 1, 2], PERHAPS WITH;",
        "        | [$n, 3], _ => DISPLAY \"wrong\";",
        "        | [$n, $other], PERHAPS =>;",
        "            DISPLAY $n + $other;",
        "            SET $n TO 42;",
        "        | _, _ => DISPLAY \"wrong\";",
        "    END MATCH;",
        "    DISPLAY $n;",
    ]);
    assert_eq!(run(&source).unwrap().output, "3\n99\n");
}

#[test]
fn supports_negative_patterns_and_nested_match() {
    let source = program(&[
        "    MATCH -2, \"Q\" WITH;",
        "        | -2, $letter =>;",
        "            MATCH $letter WITH;",
        "                | \"Q\" => DISPLAY 1;",
        "                | _ => DISPLAY 0;",
        "            END MATCH;",
        "        | _, _ => DISPLAY 0;",
        "    END MATCH;",
    ]);
    assert_eq!(run(&source).unwrap().output, "1\n");
}

#[test]
fn non_exhaustive_match_errors_and_bindings_do_not_leak() {
    let source = program(&[
        "    MATCH 1 WITH;",
        "        | 2 => DISPLAY 2;",
        "    END MATCH;",
    ]);
    assert!(check(&source).is_ok());
    assert_eq!(run(&source).unwrap_err().phase, Phase::Runtime);
    let source = program(&[
        "    MATCH 1 WITH;",
        "        | $x => DISPLAY $x;",
        "    END MATCH;",
        "    DISPLAY $x;",
    ]);
    assert_eq!(run(&source).unwrap_err().phase, Phase::Runtime);
}

#[test]
fn invalid_arm_syntax_and_arity() {
    for arm in [
        "        | 1, 2 => DISPLAY 1;",
        "        | [$x, $X] => DISPLAY 1;",
        "        | _ => RETURN 1;",
        "        | _ => EXIT PROGRAM WITH 0;",
    ] {
        assert_eq!(
            check(&program(&["    MATCH 1 WITH;", arm, "    END MATCH;"]))
                .unwrap_err()
                .phase,
            Phase::Parser
        );
    }
    assert_eq!(
        check(&program(&["    MATCH 1 WITH;", "    END MATCH;"]))
            .unwrap_err()
            .phase,
        Phase::Parser
    );
}

#[test]
fn functions_can_return_from_match_arms() {
    let source = [
        "IDENTIFICATION DIVISION;",
        "PROGRAM-ID. Test;",
        "DECLARATION DIVISION;",
        "  DECLARE FUNCTION f(INTEGER) RETURNS STRING;",
        "PROCEDURE DIVISION;",
        "    DISPLAY f(0);",
        "    EXIT PROGRAM WITH 0;",
        "FUNCTION f($x : INTEGER) RETURNS STRING;",
        "    MATCH $x WITH;",
        "        | 0 => RETURN \"zero\";",
        "        | _ => RETURN \"other\";",
        "    END MATCH;",
        "END FUNCTION f;",
        "END PROGRAM Test;",
    ]
    .iter()
    .enumerate()
    .map(|(i, line)| format!("{:06} {line}\n", (i + 1) * 10))
    .collect::<Vec<_>>()
    .concat();
    assert_eq!(run(&source).unwrap().output, "zero\n");
}

#[test]
fn match_subjects_are_evaluated_once_left_to_right() {
    let source = [
        "IDENTIFICATION DIVISION;",
        "PROGRAM-ID. Test;",
        "DECLARATION DIVISION;",
        "  DECLARE FUNCTION f(INTEGER) RETURNS INTEGER;",
        "PROCEDURE DIVISION;",
        "    MATCH f(1), f(2) WITH;",
        "        | 0, _ => DISPLAY 0;",
        "        | _, 2 => DISPLAY 3;",
        "    END MATCH;",
        "    EXIT PROGRAM WITH 0;",
        "FUNCTION f($x : INTEGER) RETURNS INTEGER;",
        "    DISPLAY $x;",
        "    RETURN $x;",
        "END FUNCTION f;",
        "END PROGRAM Test;",
    ]
    .iter()
    .enumerate()
    .map(|(i, line)| format!("{:06} {line}\n", (i + 1) * 10))
    .collect::<Vec<_>>()
    .concat();
    assert_eq!(run(&source).unwrap().output, "1\n2\n3\n");
}
