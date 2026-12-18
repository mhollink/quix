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
fn deliberately_inconsistent_indices() {
    assert_eq!(
        run(include_str!("../examples/collections.qx"))
            .unwrap()
            .output,
        "99\nQ\n3\n"
    );
    let source = program(&[
        "    LET $word : STRING = \"A×😀\";",
        "    DISPLAY $word[2];",
        "    DISPLAY $word[3];",
        "    DISPLAY LENGTH($word);",
    ]);
    assert_eq!(run(&source).unwrap().output, "×\n😀\n3\n");
}

#[test]
fn arrays_are_homogeneous_and_have_value_semantics() {
    let source = program(&[
        "    LET $a : ARRAY OF INTEGER = [INTEGER: 1, 2];",
        "    LET $b : ARRAY OF INTEGER = $a;",
        "    SET $a[0] TO 9;",
        "    DISPLAY $a;",
        "    DISPLAY $b;",
        "    DISPLAY $a != $b;",
        "    DISPLAY LENGTH([STRING:]);",
    ]);
    assert_eq!(run(&source).unwrap().output, "[9, 2]\n[1, 2]\nYES\n0\n");
}

#[test]
fn nested_arrays_and_index_precedence() {
    let source = program(&[
        "    DISPLAY [ARRAY OF INTEGER: [INTEGER: 3]][0][0] × 2;",
        "    DISPLAY [INTEGER: 10, 20][1 - 1] + 1;",
    ]);
    assert_eq!(run(&source).unwrap().output, "6\n11\n");
}

#[test]
fn collection_runtime_errors() {
    for statement in [
        "    DISPLAY [INTEGER: \"wrong\"];",
        "    DISPLAY [INTEGER: 1][-1];",
        "    DISPLAY [INTEGER: 1][1];",
        "    DISPLAY \"x\"[0];",
        "    DISPLAY \"x\"[2];",
        "    DISPLAY \"x\"[YES];",
        "    DISPLAY 1[0];",
        "    DISPLAY LENGTH(1);",
    ] {
        let source = program(&[statement]);
        assert!(check(&source).is_ok(), "{source}");
        assert_eq!(run(&source).unwrap_err().phase, Phase::Runtime);
    }
    for statement in ["    SET $a[0] TO \"wrong\";", "    SET $a[1] TO 3;"] {
        let source = program(&["    LET $a : ARRAY OF INTEGER = [INTEGER: 1];", statement]);
        assert_eq!(run(&source).unwrap_err().phase, Phase::Runtime);
    }
}

#[test]
fn malformed_array_list_rejected() {
    assert_eq!(
        check(&program(&["    DISPLAY [INTEGER: 1,];"]))
            .unwrap_err()
            .phase,
        Phase::Parser
    );
}

#[test]
fn functions_receive_arrays_by_value() {
    let source = [
        "IDENTIFICATION DIVISION;",
        "PROGRAM-ID. Test;",
        "DECLARATION DIVISION;",
        "  DECLARE FUNCTION mutate(ARRAY OF INTEGER) RETURNS INTEGER;",
        "PROCEDURE DIVISION;",
        "    LET $a : ARRAY OF INTEGER = [INTEGER: 5];",
        "    DISPLAY mutate($a);",
        "    DISPLAY $a[0];",
        "    EXIT PROGRAM WITH 0;",
        "FUNCTION mutate($a : ARRAY OF INTEGER) RETURNS INTEGER;",
        "    SET $a[0] TO 99;",
        "    RETURN $a[0];",
        "END FUNCTION mutate;",
        "END PROGRAM Test;",
    ]
    .iter()
    .enumerate()
    .map(|(i, line)| format!("{:06} {line}\n", (i + 1) * 10))
    .collect::<Vec<_>>()
    .concat();
    assert_eq!(run(&source).unwrap().output, "99\n5\n");
}
