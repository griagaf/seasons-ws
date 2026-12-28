#![warn(missing_docs)]
//! Desktop effect host and Windows command-line entry point.

#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{env, io, io::Write, process::ExitCode};

mod effects_overlay;
mod recovery;

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    match (args.next(), args.next()) {
        (None, None) => match seasons_platform::with_overlays(effects_overlay::run) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                report(&format!("Seasons: {error}"));
                ExitCode::FAILURE
            }
        },
        (Some(arg), None) if arg == "--version" => {
            if !seasons_platform::prepare_output(false) {
                return ExitCode::FAILURE;
            }
            match writeln!(io::stdout(), "Seasons {}", env!("CARGO_PKG_VERSION")) {
                Ok(()) => ExitCode::SUCCESS,
                Err(_) => ExitCode::FAILURE,
            }
        }
        _ => {
            report("Usage: seasons [--version]");
            ExitCode::FAILURE
        }
    }
}

fn report(message: &str) {
    if seasons_platform::prepare_output(true) && writeln!(io::stderr(), "{message}").is_ok() {
        return;
    }
    if let Err(error) = record_failure(message) {
        seasons_platform::show_error(&format!("{message}\n{error}"));
    }
}

fn record_failure(message: &str) -> io::Result<()> {
    let root =
        env::var_os("LOCALAPPDATA").ok_or_else(|| io::Error::other("Missing LOCALAPPDATA"))?;
    let dir = std::path::PathBuf::from(root).join("Seasons");
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join("startup.log"), format!("{message}\n"))
}
