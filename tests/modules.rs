use quix::{check, check_with_loader, run_with_loader, Phase};

const MAIN: &str = include_str!("../examples/modules.qx");
const HEADER: &str = include_str!("../examples/Math.qxh");
const MODULE: &str = include_str!("../examples/Math.qxm");

fn loader(name: &str) -> Result<String, String> {
    match name {
        "Math.qxh" => Ok(HEADER.to_owned()),
        "Math.qxm" => Ok(MODULE.to_owned()),
        _ => Err("fixture not found".to_owned()),
    }
}

#[test]
fn links_header_and_body_and_executes_qualified_call() {
    check_with_loader(MAIN, loader).unwrap();
    assert_eq!(run_with_loader(MAIN, loader).unwrap().output, "42\n");
    assert_eq!(check(MAIN).unwrap_err().phase, Phase::Link);
}

#[test]
fn syntax_check_links_all_modules_but_does_not_execute() {
    let main = MAIN.replace("double(21)", "double(\"wrong\")");
    assert!(check_with_loader(&main, loader).is_ok());
    assert_eq!(
        run_with_loader(&main, loader).unwrap_err().phase,
        Phase::Runtime
    );
}

#[test]
fn invalid_header_names_are_rejected_before_io() {
    for name in ["../Math.qxh", "sub/Math.qxh", "Math.qxm", "Math.math.qxh"] {
        let main = MAIN.replace("Math.qxh", name);
        let result = check_with_loader(&main, |_| panic!("invalid name must never reach loader"));
        assert_eq!(result.unwrap_err().phase, Phase::Parser);
    }
}

#[test]
fn missing_module_and_signature_error_report_origin() {
    let error = check_with_loader(MAIN, |name| {
        if name == "Math.qxh" {
            Ok(HEADER.to_owned())
        } else {
            Err("missing".to_owned())
        }
    })
    .unwrap_err();
    assert_eq!(error.phase, Phase::Link);
    assert_eq!(error.location.line_number, Some(30));

    let error = check_with_loader(MAIN, |name| {
        if name == "Math.qxh" {
            Ok(HEADER.replace("RETURNS INTEGER", "RETURNS STRING"))
        } else {
            loader(name)
        }
    })
    .unwrap_err();
    assert_eq!(error.phase, Phase::Parser);
    assert_eq!(error.source_file.as_deref(), Some("Math.qxm"));
}

#[test]
fn module_diagnostics_preserve_runtime_file_and_number() {
    let error = run_with_loader(MAIN, |name| {
        if name == "Math.qxm" {
            Ok(MODULE.replace("$value × 2", "$value ÷ 0"))
        } else {
            loader(name)
        }
    })
    .unwrap_err();
    assert_eq!(error.phase, Phase::Runtime);
    assert_eq!(error.source_file.as_deref(), Some("Math.qxm"));
    assert_eq!(error.location.line_number, Some(30));
}

#[test]
fn namespace_isolation_and_same_module_calls() {
    let header = HEADER.replace(
        "000040 END HEADER Math;",
        "000040   DECLARE FUNCTION helper(INTEGER) RETURNS INTEGER;\n000050 END HEADER Math;",
    );
    let module = MODULE.replace("RETURN $value × 2;", "RETURN helper($value);").replace(
        "000050 END MODULE Math;",
        "000050 FUNCTION helper($v : INTEGER) RETURNS INTEGER;\n000060     RETURN $v × 2;\n000070 END FUNCTION helper;\n000080 END MODULE Math;",
    );
    let load = |name: &str| match name {
        "Math.qxh" => Ok(header.clone()),
        "Math.qxm" => Ok(module.clone()),
        _ => loader(name),
    };
    assert_eq!(run_with_loader(MAIN, load).unwrap().output, "42\n");
    let bad = MAIN.replace("Math::double", "double");
    assert_eq!(
        run_with_loader(&bad, loader).unwrap_err().phase,
        Phase::Runtime
    );
    let error = run_with_loader(MAIN, |name| {
        if name == "Math.qxm" {
            Ok(MODULE.replace("$value × 2", "Other::f($value)"))
        } else {
            loader(name)
        }
    })
    .unwrap_err();
    assert!(error.message.contains("namespaces"));
}

#[test]
fn comments_do_not_change_strings_or_bypass_layout_rules() {
    let source = MAIN.replace(
        "DISPLAY Math::double(21);",
        "DISPLAY \"https://example.test\"; // comment",
    );
    assert_eq!(
        run_with_loader(&source, loader).unwrap().output,
        "https://example.test\n"
    );
    let too_long = MAIN.replace(
        "// because one file is not enough",
        &format!("// {}", "x".repeat(75)),
    );
    assert_eq!(
        check_with_loader(&too_long, loader).unwrap_err().phase,
        Phase::Layout
    );
    let tabbed = MAIN.replace("// because", "//\tbecause");
    assert_eq!(
        check_with_loader(&tabbed, loader).unwrap_err().phase,
        Phase::Layout
    );
    let comment_only = MAIN.replace(
        "000040 PROCEDURE DIVISION;",
        "000035 // comment only\n000040 PROCEDURE DIVISION;",
    );
    assert!(check_with_loader(&comment_only, loader).is_ok());
}
