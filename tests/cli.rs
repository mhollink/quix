use std::process::Command;

const HELLO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/hello.qx");

#[test]
fn runs_example_and_prints_output() {
    let output = Command::new(env!("CARGO_BIN_EXE_quix"))
        .args(["run", HELLO])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout.as_slice(), b"Hello World!\n");
    assert!(output.stderr.is_empty());
}

#[test]
fn syntax_check_does_not_run_program() {
    let output = Command::new(env!("CARGO_BIN_EXE_quix"))
        .args(["check", HELLO])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout.as_slice(), b"No complaints. Suspicious.\n");
}

#[test]
fn invalid_cli_usage_returns_status_two() {
    let output = Command::new(env!("CARGO_BIN_EXE_quix"))
        .arg("nonsense")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("Usage:"));
}

#[test]
fn module_paths_are_relative_to_entry_point() {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/modules.qx");
    let output = Command::new(env!("CARGO_BIN_EXE_quix"))
        .current_dir(std::env::temp_dir())
        .args(["run", file])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout.as_slice(), b"42\n");
}
