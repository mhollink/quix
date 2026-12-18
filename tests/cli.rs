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

#[test]
fn interactive_cli_flushes_prompt_before_reading_input() {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::process::Stdio;
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/input.qx");
    let mut child = Command::new(env!("CARGO_BIN_EXE_quix"))
        .args(["run", file])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let (sender, receiver) = mpsc::channel();
    let reader = thread::spawn(move || {
        let mut prompt = String::new();
        stdout.read_line(&mut prompt).unwrap();
        sender.send(prompt).unwrap();
        let mut remaining = String::new();
        stdout.read_to_string(&mut remaining).unwrap();
        sender.send(remaining).unwrap();
    });

    // Do not feed input until the prompt has actually arrived. A timeout makes
    // this a regression test for buffered-output deadlocks, not a hanging CI job.
    let prompt = receiver.recv_timeout(Duration::from_secs(5));
    if !matches!(prompt.as_deref(), Ok("What is your name?\n")) {
        let _ = child.kill();
        let _ = child.wait();
        let _ = reader.join();
        panic!("prompt did not arrive before input: {prompt:?}");
    }

    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(b"Marcel\n").unwrap();
    drop(stdin);
    let response = receiver.recv_timeout(Duration::from_secs(5));
    if !matches!(response.as_deref(), Ok("Hello, Marcel!\n")) {
        let _ = child.kill();
        let _ = child.wait();
        let _ = reader.join();
        panic!("unexpected response: {response:?}");
    }

    reader.join().unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
}

#[test]
fn cli_eof_reports_source_location_without_discarding_prompt() {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/input.qx");
    let output = Command::new(env!("CARGO_BIN_EXE_quix"))
        .args(["run", file])
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(output.stdout.as_slice(), b"What is your name?\n");
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("Runtime error at physical line 6"));
    assert!(error.contains("ACCEPT INPUT reached end of input"));
}
