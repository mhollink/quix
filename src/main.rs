//! The command-line adapter handles filesystem I/O and exit codes. The interpreter stays independent of the process and terminal.

use std::env;
use std::fs;
use std::io::{self, Write};
use std::process::ExitCode;

const USAGE: &str = "Usage: quix <run|check> <program.qx>\n       quix --version";

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if args.len() == 1 && args[0] == "--version" {
        println!("Quix {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    if args.len() == 1 && (args[0] == "--help" || args[0] == "-h") {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    if args.len() != 2 || (args[0] != "run" && args[0] != "check") {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }

    let source = match fs::read_to_string(&args[1]) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("Cannot read {:?}: {error}", args[1]);
            return ExitCode::FAILURE;
        }
    };

    if args[0] == "check" {
        return match quix::check(&source) {
            Ok(()) => {
                println!("No complaints. Suspicious.");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("{error}");
                ExitCode::FAILURE
            }
        };
    }

    match quix::run(&source) {
        Ok(result) => {
            if let Err(error) = io::stdout().lock().write_all(result.output.as_bytes()) {
                eprintln!("Could not write output: {error}");
                return ExitCode::FAILURE;
            }
            ExitCode::from(result.exit_code)
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
