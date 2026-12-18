use quix::{check, run, Phase};

// Number source lines mechanically without obscuring indentation in tests.
fn program(body: &[&str]) -> String {
    let mut lines = vec![
        "IDENTIFICATION DIVISION;",
        "PROGRAM-ID. Test;",
        "PROCEDURE DIVISION;",
    ];
    lines.extend(body);
    lines.push("END PROGRAM Test;");
    lines
        .iter()
        .enumerate()
        .map(|(i, line)| format!("{:06} {line}\n", (i + 1) * 10))
        .collect::<Vec<_>>()
        .concat()
}

#[test]
fn fizzbuzz() {
    let result = run(include_str!("../examples/fizzbuzz.qx")).unwrap();
    let expected = (1..=100)
        .map(|i| match (i % 3, i % 5) {
            (0, 0) => "FizzBuzz".to_owned(),
            (0, _) => "Fizz".to_owned(),
            (_, 0) => "Buzz".to_owned(),
            _ => i.to_string(),
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    assert_eq!(result.output, expected);
}

#[test]
fn nested_scopes_and_mutation() {
    let source = program(&[
        "    LET $sum : INTEGER = 0;",
        "    LET $i : INTEGER = 0;",
        "    PERFORM VARYING $i FROM 1 BY 1 UNTIL $i > 3;",
        "        LET $local : INTEGER = $i × 2;",
        "        SET $sum TO $sum + $local;",
        "    END PERFORM;",
        "    IF $sum IS NOT EQUAL TO 12 THEN;",
        "        DISPLAY \"wrong\";",
        "    OTHERWISE;",
        "        LET $sum : STRING = \"shadow\";",
        "        DISPLAY $sum;",
        "    END IF;",
        "    DISPLAY $sum;",
        "    EXIT PROGRAM WITH 0;",
    ]);
    assert_eq!(run(&source).unwrap().output, "shadow\n12\n");
}

#[test]
fn conditions_are_strict_and_perhaps_is_not_truthy() {
    for condition in ["PERHAPS", "1", "\"YES\""] {
        let line = format!("    IF {condition} THEN;");
        let source = program(&[
            &line,
            "        DISPLAY 1;",
            "    END IF;",
            "    EXIT PROGRAM WITH 0;",
        ]);
        assert!(check(&source).is_ok());
        assert_eq!(run(&source).unwrap_err().phase, Phase::Runtime);
    }
    let source = program(&[
        "    LET $decision : BOOLEAN = PERHAPS;",
        "    DISPLAY $decision;",
        "    DISPLAY $decision == PERHAPS;",
        "    EXIT PROGRAM WITH 0;",
    ]);
    assert_eq!(run(&source).unwrap().output, "PERHAPS\nYES\n");
}

#[test]
fn loop_pretests_and_evaluates_step_once() {
    let source = program(&[
        "    LET $i : INTEGER = 0;",
        "    LET $step : INTEGER = 2;",
        "    PERFORM VARYING $i FROM 1 BY $step UNTIL $i > 4;",
        "        DISPLAY $i;",
        "        SET $step TO 8;",
        "    END PERFORM;",
        "    PERFORM VARYING $i FROM 10 BY 1 UNTIL $i > 4;",
        "        DISPLAY 999;",
        "    END PERFORM;",
        "    DISPLAY $i;",
        "    EXIT PROGRAM WITH 0;",
    ]);
    assert_eq!(run(&source).unwrap().output, "1\n3\n10\n");
}

#[test]
fn bad_control_flow_is_rejected() {
    for body in [
        vec![
            "    IF YES THEN;",
            "        DISPLAY 1;",
            "    END PERFORM;",
            "    EXIT PROGRAM WITH 0;",
        ],
        vec![
            "    IF YES THEN;",
            "        EXIT PROGRAM WITH 0;",
            "    END IF;",
            "    EXIT PROGRAM WITH 0;",
        ],
    ] {
        assert_eq!(check(&program(&body)).unwrap_err().phase, Phase::Parser);
    }
    for body in [
        vec!["    SET $missing TO 1;"],
        vec!["    LET $x : INTEGER = 1;", "    SET $x TO \"text\";"],
        vec![
            "    LET $i : INTEGER = 0;",
            "    PERFORM VARYING $i FROM 1 BY 0 UNTIL YES;",
            "    END PERFORM;",
        ],
        vec![
            "    IF YES THEN;",
            "        LET $x : INTEGER = 1;",
            "    END IF;",
            "    DISPLAY $x;",
        ],
    ] {
        let mut body = body;
        body.push("    EXIT PROGRAM WITH 0;");
        assert_eq!(run(&program(&body)).unwrap_err().phase, Phase::Runtime);
    }
}
