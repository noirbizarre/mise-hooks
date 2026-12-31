//! The mh binary.

#![allow(clippy::result_large_err)]

use std::process::ExitCode;

use clap::Parser;
use miette_console::ConsoleHandler;

mod check;
mod cli;
mod content;
mod discovery;
mod dispatch;
mod error;
mod filter;
mod git;
mod install;
mod list;
mod mise;
mod recheck;
mod sources;
mod tags;
mod types;

use cli::{Cli, Command};

fn main() -> ExitCode {
    let args = Cli::parse();
    let verbose = args.verbose > 0 || std::env::var_os("RUST_BACKTRACE").is_some();
    install_report_handler(verbose);

    let result = match args.command {
        Command::List { event } => list::run(event).map(|()| ExitCode::SUCCESS),
        Command::Install { repo } => install::install(repo).map(|()| ExitCode::SUCCESS),
        Command::Uninstall { repo } => install::uninstall(repo).map(|()| ExitCode::SUCCESS),
        Command::Run { event, args } => dispatch::run(event, &args),
        Command::Check { check } => check::run(check).map(|()| ExitCode::SUCCESS),
    };

    match result {
        Ok(code) => code,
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
