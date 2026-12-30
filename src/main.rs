//! The mh binary.

#![allow(clippy::result_large_err)]

use std::process::ExitCode;

use clap::Parser;
use miette_console::ConsoleHandler;

mod cli;
mod discovery;
mod error;
mod git;
mod install;
mod list;
mod mise;
mod tags;

use cli::{Cli, Command};

fn main() -> ExitCode {
    let args = Cli::parse();
    let verbose = args.verbose > 0 || std::env::var_os("RUST_BACKTRACE").is_some();
    install_report_handler(verbose);

    let result = match args.command {
        Command::List { event } => list::run(event),
        Command::Install { repo } => install::install(repo),
        Command::Uninstall { repo } => install::uninstall(repo),
        // Until the dispatcher lands (issue #4), installed hooks let Git
        // continue, but say so: a silent success would pass for a check.
        Command::Run { event, .. } => {
            eprintln!("mh does not run the tasks of {event} yet.");
            Ok(())
        }
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // Rendered here rather than returned as `miette::Result`, so the
            // exit code is chosen explicitly instead of inherited from
            // whatever the report wrapper decides.
            eprintln!("{:?}", miette::Report::new(error));
            ExitCode::FAILURE
        }
    }
}

/// Install the handler that renders errors.
///
/// `--verbose` (or `RUST_BACKTRACE`, so a bug report already carries it)
/// prints the full cause chain; otherwise only the primary diagnostic
/// shows, since a source error the user did not ask for is noise more
/// often than it is the answer. Colour is left to the handler's own
/// auto-detection so `NO_COLOR` still produces plain output.
fn install_report_handler(verbose: bool) {
    // Only fails when a handler is already installed, which `main` rules out.
    let _ = ConsoleHandler::builder().causes(verbose).build().install();
}
