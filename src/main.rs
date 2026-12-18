//! The command-line adapter handles filesystem I/O and exit codes. The interpreter stays independent of the process and terminal.

use std::env;
use std::fs;
use std::io;
use std::path::Path;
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

    // Resolve includes relative to the entry point, not the current working
    // directory. The core validates filenames before requesting any reads.
    let directory = Path::new(&args[1])
        .parent()
        .unwrap_or_else(|| Path::new("."));
    let loader = |filename: &str| {
        fs::read_to_string(directory.join(filename)).map_err(|error| error.to_string())
    };

    if args[0] == "check" {
        return match quix::check_with_loader(&source, loader) {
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

    // Lock the host streams for the whole run, rather than opening them for
    // every statement. The core flushes DISPLAY before ACCEPT can block.
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut input = stdin.lock();
    let mut output = stdout.lock();
    match quix::run_with_loader_and_io(&source, loader, &mut input, &mut output) {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
