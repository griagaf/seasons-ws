#![warn(missing_docs)]
//! Desktop effect host and Windows command-line entry point.

#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{env, io, io::Write, process::ExitCode};

mod effects_overlay;
mod log;
mod preferences;
mod recovery;

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    match (args.next(), args.next()) {
        (None, None) => match launch() {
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

fn launch() -> Result<(), effects_overlay::RunError> {
    let Some(_instance) = seasons_platform::Instance::acquire()? else {
        return Ok(());
    };
    let mut preferences = preferences::Preferences::open();
    let pause_hotkey = preferences.values.pause_hotkey.clone();
    let result = seasons_platform::with_overlays(
        preferences.values.emergency_exit,
        &pause_hotkey,
        |overlays| effects_overlay::run(overlays, &mut preferences),
    );
    preferences.finish();
    result
}

fn report(message: &str) {
    if seasons_platform::prepare_output(true) && writeln!(io::stderr(), "{message}").is_ok() {
        return;
    }
    if let Err(error) = log::record(message) {
        seasons_platform::show_error(&format!("{message}\n{error}"));
    }
}
