use quix::{check, run, run_with_loader, Phase};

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

fn function_program(body: &[&str]) -> String {
    let mut lines = vec![
        "IDENTIFICATION DIVISION;",
        "PROGRAM-ID. Test;",
        "DECLARATION DIVISION;",
        "  DECLARE FUNCTION f() RETURNS INTEGER;",
        "PROCEDURE DIVISION;",
        "    DISPLAY f();",
        "    EXIT PROGRAM WITH 0;",
        "FUNCTION f() RETURNS INTEGER;",
    ];
    lines.extend(body);
    lines.extend(["END FUNCTION f;", "END PROGRAM Test;"]);
    source(&lines)
}

#[test]
fn documented_example() {
    let example = include_str!("../examples/exceptions.qx");
    check(example).unwrap();
    assert_eq!(
        run(example).unwrap().output,
        "RUNTIME: division by zero\nPaperwork complete.\n"
    );
}

#[test]
fn runtime_and_user_exceptions_select_their_own_handlers() {
    let input = program(&[
        "    ATTEMPT;",
        "        THROW EXCEPTION WITH \"rejected\";",
        "    CATCH RUNTIME INTO $e;",
        "        DISPLAY \"wrong\";",
        "    CATCH EXCEPTION INTO $e;",
        "        DISPLAY PHASE($e) . \": \" . MESSAGE($e);",
        "    CATCH ANY INTO $e;",
        "        DISPLAY \"wrong\";",
        "    FINALLY;",
        "        DISPLAY \"filed\";",
        "    END ATTEMPT;",
        "    ATTEMPT;",
        "        DISPLAY *NULL(INTEGER);",
        "    CATCH ANY INTO $e;",
        "        DISPLAY PHASE($e) . \": \" . MESSAGE($e);",
        "    FINALLY;",
        "    END ATTEMPT;",
    ]);
    assert_eq!(
        run(&input).unwrap().output,
        "EXCEPTION: rejected\nfiled\nRUNTIME: null pointer dereference\n"
    );
}

#[test]
fn a_successful_attempt_skips_handlers_and_keeps_side_effects() {
    let input = program(&[
        "    LET $n : INTEGER = 1;",
        "    ATTEMPT;",
        "        SET $n TO 2;",
        "        DISPLAY \"success\";",
        "    CATCH ANY INTO $e;",
        "        DISPLAY \"wrong\";",
        "    FINALLY;",
        "        SET $n TO $n + 1;",
        "    END ATTEMPT;",
        "    DISPLAY $n;",
    ]);
    assert_eq!(run(&input).unwrap().output, "success\n3\n");
}

#[test]
fn mutations_and_output_before_a_handled_error_are_not_rolled_back() {
    let input = program(&[
        "    LET $n : INTEGER = 1;",
        "    ATTEMPT;",
        "        SET $n TO 9;",
        "        DISPLAY \"before\";",
        "        DISPLAY 1 ÷ 0;",
        "        DISPLAY \"unreachable\";",
        "    CATCH ANY INTO $e;",
        "        DISPLAY $n;",
        "    FINALLY;",
        "        DISPLAY \"after\";",
        "    END ATTEMPT;",
    ]);
    assert_eq!(run(&input).unwrap().output, "before\n9\nafter\n");
}

#[test]
fn unhandled_inner_exception_runs_finally_then_reaches_outer_handler() {
    let input = program(&[
        "    ATTEMPT;",
        "        ATTEMPT;",
        "            THROW EXCEPTION WITH \"inner\";",
        "        CATCH RUNTIME INTO $e;",
        "            DISPLAY \"wrong\";",
        "        FINALLY;",
        "            DISPLAY \"inner cleanup\";",
        "        END ATTEMPT;",
        "    CATCH EXCEPTION INTO $e;",
        "        DISPLAY MESSAGE($e);",
        "    FINALLY;",
        "        DISPLAY \"outer cleanup\";",
        "    END ATTEMPT;",
    ]);
    assert_eq!(
        run(&input).unwrap().output,
        "inner cleanup\ninner\nouter cleanup\n"
    );
}

#[test]
fn throwing_in_a_handler_does_not_try_sibling_handlers() {
    let input = program(&[
        "    ATTEMPT;",
        "        ATTEMPT;",
        "            DISPLAY 1 ÷ 0;",
        "        CATCH RUNTIME INTO $e;",
        "            THROW EXCEPTION WITH \"new\";",
        "        CATCH ANY INTO $e;",
        "            DISPLAY \"wrong\";",
        "        FINALLY;",
        "            DISPLAY \"cleanup\";",
        "        END ATTEMPT;",
        "    CATCH EXCEPTION INTO $e;",
        "        DISPLAY MESSAGE($e);",
        "    FINALLY;",
        "    END ATTEMPT;",
    ]);
    assert_eq!(run(&input).unwrap().output, "cleanup\nnew\n");
}

#[test]
fn rethrow_retains_original_phase_and_location() {
    let input = program(&[
        "    ATTEMPT;",
        "        DISPLAY 1 ÷ 0;",
        "    CATCH RUNTIME INTO $e;",
        "        LET $copy : EXCEPTION = $e;",
        "        THROW EXCEPTION WITH $copy;",
        "    FINALLY;",
        "    END ATTEMPT;",
    ]);
    let error = run(&input).unwrap_err();
    assert_eq!(error.phase, Phase::Runtime);
    assert_eq!(error.location.line_number, Some(50));
    assert_eq!(error.source_file.as_deref(), Some("<main>"));
    assert_eq!(error.message, "division by zero");
}

#[test]
fn exception_binding_and_attempt_locals_are_scoped() {
    let input = program(&[
        "    LET $e : STRING = \"outer\";",
        "    ATTEMPT;",
        "        LET $temporary : INTEGER = 1;",
        "        THROW EXCEPTION WITH \"inside\";",
        "    CATCH EXCEPTION INTO $e;",
        "        DISPLAY MESSAGE($e);",
        "    FINALLY;",
        "        DISPLAY $e;",
        "    END ATTEMPT;",
        "    DISPLAY $e;",
    ]);
    assert_eq!(run(&input).unwrap().output, "inside\nouter\nouter\n");

    let out_of_scope = input.replace("DISPLAY MESSAGE($e);", "DISPLAY $temporary;");
    assert_eq!(run(&out_of_scope).unwrap_err().phase, Phase::Runtime);
}

#[test]
fn caught_dangling_pointers_still_produce_runtime_errors() {
    let input = program(&[
        "    LET $p : POINTER TO INTEGER = NULL(INTEGER);",
        "    ATTEMPT;",
        "        LET $n : INTEGER = 8;",
        "        SET $p TO &$n;",
        "        THROW EXCEPTION WITH \"leave scope\";",
        "    CATCH ANY INTO $e;",
        "        DISPLAY $p;",
        "    FINALLY;",
        "    END ATTEMPT;",
        "    ATTEMPT;",
        "        DISPLAY *$p;",
        "    CATCH RUNTIME INTO $e;",
        "        DISPLAY MESSAGE($e);",
        "    FINALLY;",
        "    END ATTEMPT;",
    ]);
    assert_eq!(
        run(&input).unwrap().output,
        "DANGLING\ndangling pointer dereference\n"
    );
}

#[test]
fn finally_runs_before_return_from_body_or_handler() {
    for statement in ["        RETURN 4;", "        THROW EXCEPTION WITH \"x\";"] {
        let input = function_program(&[
            "    ATTEMPT;",
            statement,
            "    CATCH EXCEPTION INTO $e;",
            "        RETURN 4;",
            "    FINALLY;",
            "        DISPLAY \"cleanup\";",
            "    END ATTEMPT;",
        ]);
        assert_eq!(run(&input).unwrap().output, "cleanup\n4\n");
    }
}

#[test]
fn finally_can_override_return_or_error_and_skips_its_own_catches() {
    for statement in ["        RETURN 4;", "        THROW EXCEPTION WITH \"x\";"] {
        let input = function_program(&[
            "    ATTEMPT;",
            statement,
            "    CATCH RUNTIME INTO $e;",
            "        RETURN 5;",
            "    FINALLY;",
            "        RETURN 6;",
            "    END ATTEMPT;",
        ]);
        assert_eq!(run(&input).unwrap().output, "6\n");
    }

    let input = function_program(&[
        "    ATTEMPT;",
        "        RETURN 4;",
        "    CATCH ANY INTO $e;",
        "        RETURN 5;",
        "    FINALLY;",
        "        THROW EXCEPTION WITH \"replacement\";",
        "    END ATTEMPT;",
    ]);
    let error = run(&input).unwrap_err();
    assert_eq!(error.phase, Phase::Exception);
    assert_eq!(error.message, "replacement");
}

#[test]
fn module_handler_preserves_origin_when_rethrowing_to_main() {
    let main = source(&[
        "IDENTIFICATION DIVISION;",
        "PROGRAM-ID. Test;",
        "INCLUDE \"Faults.qxh\";",
        "PROCEDURE DIVISION;",
        "    ATTEMPT;",
        "        DISPLAY Faults::fail();",
        "    CATCH EXCEPTION INTO $e;",
        "        DISPLAY DIAGNOSTIC($e);",
        "    FINALLY;",
        "    END ATTEMPT;",
        "    EXIT PROGRAM WITH 0;",
        "END PROGRAM Test;",
    ]);
    let header = source(&[
        "HEADER-ID. Faults;",
        "DECLARATION DIVISION;",
        "  DECLARE FUNCTION fail() RETURNS INTEGER;",
        "END HEADER Faults;",
    ]);
    let module = source(&[
        "MODULE-ID. Faults;",
        "FUNCTION fail() RETURNS INTEGER;",
        "    ATTEMPT;",
        "        THROW EXCEPTION WITH \"module failure\";",
        "    CATCH EXCEPTION INTO $e;",
        "        THROW EXCEPTION WITH $e;",
        "    FINALLY;",
        "    END ATTEMPT;",
        "END FUNCTION fail;",
        "END MODULE Faults;",
    ]);
    let loader = |file: &str| match file {
        "Faults.qxh" => Ok(header.clone()),
        "Faults.qxm" => Ok(module.clone()),
        _ => Err("unexpected file".to_owned()),
    };
    let result = run_with_loader(&main, loader).unwrap();
    assert_eq!(result.output, "Error at 0x28: module failure\n");

    // The short display does not erase the original module location. Rethrow
    // through the entry point and inspect the same structured diagnostic.
    let uncaught = main.replace("DISPLAY DIAGNOSTIC($e);", "THROW EXCEPTION WITH $e;");
    let error = run_with_loader(&uncaught, loader).unwrap_err();
    assert_eq!(error.phase, Phase::Exception);
    assert_eq!(error.source_file.as_deref(), Some("Faults.qxm"));
    assert_eq!(error.location.physical_line, 4);
    assert_eq!(error.location.line_number, Some(40));
    assert_eq!(error.to_string(), "Error at 0x28: module failure");
}

#[test]
fn mandatory_paperwork_and_invalid_selectors_are_parser_errors() {
    for body in [
        vec!["    ATTEMPT;", "    FINALLY;", "    END ATTEMPT;"],
        vec!["    ATTEMPT;", "    CATCH ANY INTO $e;", "    END ATTEMPT;"],
        vec!["    ATTEMPT;", "    CATCH ANY INTO $e;", "    FINALLY;"],
        vec![
            "    ATTEMPT;",
            "    CATCH RUNTIME INTO $e;",
            "    CATCH RUNTIME INTO $e;",
            "    FINALLY;",
            "    END ATTEMPT;",
        ],
        vec![
            "    ATTEMPT;",
            "    CATCH ANY INTO $e;",
            "    CATCH EXCEPTION INTO $e;",
            "    FINALLY;",
            "    END ATTEMPT;",
        ],
        vec![
            "    ATTEMPT;",
            "    CATCH ANY;",
            "    FINALLY;",
            "    END ATTEMPT;",
        ],
        vec![
            "    ATTEMPT;",
            "        RETURN 1;",
            "    CATCH ANY INTO $e;",
            "    FINALLY;",
            "    END ATTEMPT;",
        ],
    ] {
        assert_eq!(check(&program(&body)).unwrap_err().phase, Phase::Parser);
    }
}

#[test]
fn invalid_throw_and_accessor_operands_are_runtime_errors() {
    for statement in [
        "    THROW EXCEPTION WITH 3;",
        "    DISPLAY MESSAGE(1);",
        "    DISPLAY PHASE(\"text\");",
        "    DISPLAY DIAGNOSTIC(YES);",
    ] {
        let input = program(&[statement]);
        check(&input).unwrap();
        assert_eq!(run(&input).unwrap_err().phase, Phase::Runtime);
    }
}

#[test]
fn syntax_and_link_failures_are_not_catchable() {
    let input = program(&[
        "    ATTEMPT;",
        "        DISPLAY ;",
        "    CATCH ANY INTO $e;",
        "        DISPLAY \"wrong\";",
        "    FINALLY;",
        "    END ATTEMPT;",
    ]);
    assert_eq!(run(&input).unwrap_err().phase, Phase::Parser);

    let input = program(&[
        "    ATTEMPT;",
        "        THROW EXCEPTION WITH \"x\";",
        "    CATCH ANY INTO $e;",
        "    FINALLY;",
        "    END ATTEMPT;",
    ])
    .replace(
        "000030 PROCEDURE",
        "000025 INCLUDE \"Missing.qxh\";\n000030 PROCEDURE",
    );
    assert_eq!(run(&input).unwrap_err().phase, Phase::Link);
}

#[test]
fn main_diagnostic_rethrown_by_module_retains_main_origin() {
    let main = source(&[
        "IDENTIFICATION DIVISION;",
        "PROGRAM-ID. Test;",
        "INCLUDE \"Faults.qxh\";",
        "PROCEDURE DIVISION;",
        "    ATTEMPT;",
        "        DISPLAY 1 ÷ 0;",
        "    CATCH RUNTIME INTO $e;",
        "        DISPLAY Faults::raise($e);",
        "    FINALLY;",
        "    END ATTEMPT;",
        "    EXIT PROGRAM WITH 0;",
        "END PROGRAM Test;",
    ]);
    let header = source(&[
        "HEADER-ID. Faults;",
        "DECLARATION DIVISION;",
        "  DECLARE FUNCTION raise(EXCEPTION) RETURNS INTEGER;",
        "END HEADER Faults;",
    ]);
    let module = source(&[
        "MODULE-ID. Faults;",
        "FUNCTION raise($e : EXCEPTION) RETURNS INTEGER;",
        "    THROW EXCEPTION WITH $e;",
        "END FUNCTION raise;",
        "END MODULE Faults;",
    ]);
    let error = run_with_loader(&main, |file| match file {
        "Faults.qxh" => Ok(header.clone()),
        "Faults.qxm" => Ok(module.clone()),
        _ => Err("unexpected file".to_owned()),
    })
    .unwrap_err();
    assert_eq!(error.phase, Phase::Runtime);
    assert_eq!(error.source_file.as_deref(), Some("<main>"));
    assert_eq!(error.location.line_number, Some(60));
}

#[test]
fn exceptions_can_be_returned_and_stored_as_ordinary_typed_values() {
    let input = source(&[
        "IDENTIFICATION DIVISION;",
        "PROGRAM-ID. Test;",
        "DECLARATION DIVISION;",
        "  DECLARE FUNCTION f() RETURNS EXCEPTION;",
        "PROCEDURE DIVISION;",
        "    LET $e : EXCEPTION = f();",
        "    LET $p : POINTER TO EXCEPTION = &$e;",
        "    DISPLAY MESSAGE(*$p);",
        "    DISPLAY $e == *$p;",
        "    EXIT PROGRAM WITH 0;",
        "FUNCTION f() RETURNS EXCEPTION;",
        "    ATTEMPT;",
        "        THROW EXCEPTION WITH \"report\";",
        "    CATCH ANY INTO $e;",
        "        RETURN $e;",
        "    FINALLY;",
        "    END ATTEMPT;",
        "END FUNCTION f;",
        "END PROGRAM Test;",
    ]);
    assert_eq!(run(&input).unwrap().output, "report\nYES\n");
}
