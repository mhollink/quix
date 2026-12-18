use quix::{check, run, Phase};

fn program(body: &[&str]) -> String {
    let mut source = String::from(
        "000010 IDENTIFICATION DIVISION;\n000020 PROGRAM-ID. Test;\n000030 PROCEDURE DIVISION;\n",
    );
    for (index, statement) in body.iter().enumerate() {
        source.push_str(&format!("{:06}     {statement}\n", 40 + index * 10));
    }
    source.push_str(&format!("{:06} END PROGRAM Test;\n", 40 + body.len() * 10));
    source
}

#[test]
fn documented_examples_run() {
    let hello = run(include_str!("../examples/hello.qx")).unwrap();
    assert_eq!(hello.output, "Hello World!\n");
    assert_eq!(hello.exit_code, 0);
    let arithmetic = run(include_str!("../examples/arithmetic.qx")).unwrap();
    assert_eq!(arithmetic.output, "The result is: 24\n");
}

#[test]
fn arithmetic_precedence_and_associativity() {
    let source = program(&[
        "DISPLAY 2 + 3 × 4;",
        "DISPLAY (2 + 3) × 4;",
        "DISPLAY 20 ÷ 2 ÷ 2;",
        "DISPLAY 10 - 3 - 2;",
        "DISPLAY -7 ÷ 2;",
        "DISPLAY -7 % 2;",
        "DISPLAY 2 × -3;",
        "EXIT PROGRAM WITH 17;",
    ]);
    let result = run(&source).unwrap();
    assert_eq!(result.output, "14\n20\n5\n5\n-3\n-1\n-6\n");
    assert_eq!(result.exit_code, 17);
}

#[test]
fn variables_are_case_insensitive_and_typed() {
    let source = program(&[
        "LET $tExT : STRING = \"Total: \";",
        "LET $num : INTEGER = 8;",
        "DISPLAY $TEXT . $NUM + 4;",
        "EXIT PROGRAM WITH 0;",
    ]);
    assert_eq!(run(&source).unwrap().output, "Total: 12\n");
}

#[test]
fn string_escapes() {
    let source = program(&[r#"DISPLAY "A\"B\\C\nD";"#, "EXIT PROGRAM WITH 0;"]);
    assert_eq!(run(&source).unwrap().output, "A\"B\\C\nD\n");
}

#[test]
fn validates_unicode_length_in_characters_not_bytes() {
    let accepted = format!("DISPLAY \"{}\";", "×".repeat(50));
    let rejected = format!("DISPLAY \"{}\";", "×".repeat(51));
    let ok = program(&[&accepted, "EXIT PROGRAM WITH 0;"]);
    assert_eq!(ok.lines().nth(3).unwrap().chars().count(), 72);
    assert!(check(&ok).is_ok());
    let bad = program(&[&rejected, "EXIT PROGRAM WITH 0;"]);
    assert_eq!(bad.lines().nth(3).unwrap().chars().count(), 73);
    assert_eq!(check(&bad).unwrap_err().phase, Phase::Layout);
}

#[test]
fn crlf_supported() {
    let source = program(&["EXIT PROGRAM WITH 0;"]).replace('\n', "\r\n");
    assert!(check(&source).is_ok());
}

#[test]
fn layout_errors() {
    let valid = program(&["DISPLAY 1;", "EXIT PROGRAM WITH 0;"]);
    for bad in [
        valid.replace("000020", "000010"),
        valid.replace("000020", "000001"),
        valid.replace("000020 ", "00002 "),
        valid.replace("000020 ", "000020"),
        valid.replace("     DISPLAY", "    DISPLAY"),
        valid.replace("     DISPLAY", "      DISPLAY"),
        valid.replace("     DISPLAY", "\tDISPLAY"),
        valid.replace("000020 PROGRAM-ID. Test;\n", "\n000020 PROGRAM-ID. Test;\n"),
        valid.trim_end().to_string(),
    ] {
        assert_eq!(check(&bad).unwrap_err().phase, Phase::Layout, "{bad}");
    }
}

#[test]
fn rejects_ascii_multiplication_and_division() {
    for (statement, expected) in [
        ("DISPLAY 2 * 3;", Phase::Parser),
        ("DISPLAY 8 / 2;", Phase::Lexer),
    ] {
        let source = program(&[statement, "EXIT PROGRAM WITH 0;"]);
        assert_eq!(check(&source).unwrap_err().phase, expected);
    }
}

#[test]
fn rejects_malformed_strings() {
    for statement in [r#"DISPLAY "unfinished;"#, r#"DISPLAY "\q";"#] {
        assert_eq!(
            check(&program(&[statement, "EXIT PROGRAM WITH 0;"]))
                .unwrap_err()
                .phase,
            Phase::Lexer
        );
    }
}

#[test]
fn requires_semicolons_and_one_statement_per_line() {
    for statement in ["DISPLAY 1", "DISPLAY 1; DISPLAY 2;", "DISPLAY (1 + 2;"] {
        assert_eq!(
            check(&program(&[statement, "EXIT PROGRAM WITH 0;"]))
                .unwrap_err()
                .phase,
            Phase::Parser
        );
    }
}

#[test]
fn enforces_program_structure() {
    let valid = program(&["EXIT PROGRAM WITH 0;"]);
    for invalid in [
        valid.replace("IDENTIFICATION", "identification"),
        valid.replace("PROCEDURE DIVISION;", "UNKNOWN DIVISION;"),
        valid.replace("END PROGRAM Test;", "END PROGRAM TEST;"),
        program(&["DISPLAY 1;"]),
        program(&["EXIT PROGRAM WITH 0;", "DISPLAY 1;"]),
        format!("{valid}000999 DISPLAY 1;\n"),
    ] {
        assert_eq!(
            check(&invalid).unwrap_err().phase,
            Phase::Parser,
            "{invalid}"
        );
    }
    assert!(check("").is_err());
}

#[test]
fn runtime_rejects_bad_types_and_undeclared_variables() {
    for statement in [
        "DISPLAY $missing;",
        "LET $value : INTEGER = \"text\";",
        "LET $value : STRING = 1;",
        "DISPLAY \"a\" + \"b\";",
        "DISPLAY -\"a\";",
    ] {
        let source = program(&[statement, "EXIT PROGRAM WITH 0;"]);
        assert!(check(&source).is_ok());
        assert_eq!(run(&source).unwrap_err().phase, Phase::Runtime);
    }
}

#[test]
fn variables_cannot_be_redeclared() {
    let source = program(&[
        "LET $x : INTEGER = 1;",
        "LET $X : INTEGER = 2;",
        "EXIT PROGRAM WITH 0;",
    ]);
    assert_eq!(run(&source).unwrap_err().phase, Phase::Runtime);
}

#[test]
fn checked_arithmetic_errors() {
    for statement in [
        "DISPLAY 3 ÷ 0;",
        "DISPLAY 3 % 0;",
        "DISPLAY 9223372036854775807 + 1;",
        "DISPLAY 9223372036854775807 × 2;",
        "DISPLAY (-9223372036854775807 - 1) ÷ -1;",
        "DISPLAY -(-9223372036854775807 - 1);",
    ] {
        assert_eq!(
            run(&program(&[statement, "EXIT PROGRAM WITH 0;"]))
                .unwrap_err()
                .phase,
            Phase::Runtime
        );
    }
}

#[test]
fn invalid_exit_status() {
    for statement in [
        "EXIT PROGRAM WITH -1;",
        "EXIT PROGRAM WITH 256;",
        "EXIT PROGRAM WITH \"0\";",
    ] {
        assert_eq!(
            run(&program(&[statement])).unwrap_err().phase,
            Phase::Runtime
        );
    }
}

#[test]
fn numbered_diagnostics_are_hexadecimal() {
    let error = run(&program(&["DISPLAY 1 ÷ 0;", "EXIT PROGRAM WITH 0;"])).unwrap_err();
    assert_eq!(error.location.physical_line, 4);
    assert_eq!(error.location.line_number, Some(40));
    assert!(error.to_string().contains("0x28"));
}
