#![forbid(unsafe_code)]

use std::{env, io, io::Write, process::ExitCode};

mod effects_overlay;
mod recovery;

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    match (args.next(), args.next()) {
        (None, None) => match seasons_platform::with_overlays(effects_overlay::run) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                let _ = writeln!(io::stderr(), "Seasons: {error}");
                ExitCode::FAILURE
            }
        },
        (Some(arg), None) if arg == "--version" => {
            match writeln!(io::stdout(), "Seasons {}", env!("CARGO_PKG_VERSION")) {
                Ok(()) => ExitCode::SUCCESS,
                Err(_) => ExitCode::FAILURE,
            }
        }
        _ => {
            let _ = writeln!(io::stderr(), "Usage: seasons [--version]");
            ExitCode::FAILURE
        }
    }
}
