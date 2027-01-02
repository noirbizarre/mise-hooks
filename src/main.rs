//! The mh binary.

#![allow(clippy::result_large_err)]

use std::process::ExitCode;

use console_colors::{ColorLevel, Stream, detect_stream};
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
mod progress;
mod recheck;
mod report;
mod sources;
mod tags;
mod types;

use clap::CommandFactory;
use clap::error::ErrorKind;
use cli::{Cli, Command};

fn main() -> ExitCode {
    // Rather than `Cli::parse()`: it also records `--color` or `--no-color`, so
    // that help, argument errors and error reports all follow the same choice.
    let args: Cli = console_colors::parse();

    let verbose = args.verbose > 0 || std::env::var_os("RUST_BACKTRACE").is_some();
    follow_colors();
    install_diagnostic_handler(verbose);

    // Ignoring them would run something else than what the user asked for.
    if args.command.is_some() && args.run.is_used() {
        console_colors::exit_with_clap_error(Cli::command().error(
            ErrorKind::ArgumentConflict,
            "an event or '--all' cannot be used before a subcommand",
        ));
    }

    let result = match args.command.unwrap_or(Command::Run(args.run)) {
        Command::List { event } => list::run(event).map(|()| ExitCode::SUCCESS),
        Command::Install {
            events,
            exclude,
            repo,
        } => install::install(repo, &events, &exclude).map(|()| ExitCode::SUCCESS),
        Command::Uninstall { repo } => install::uninstall(repo).map(|()| ExitCode::SUCCESS),
        Command::Run(run) => dispatch::run(&run, args.verbose > 0),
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

/// Give `console` the colors that `console-colors` detected.
///
/// `console` ignores the options and reads fewer variables, so the output of
/// commands would otherwise not have color when error reports do.
fn follow_colors() {
    let stdout = detect_stream(Stream::Stdout);
    let stderr = detect_stream(Stream::Stderr);
    console::set_colors_enabled(stdout.has_color());
    console::set_colors_enabled_stderr(stderr.has_color());
    console::set_true_colors_enabled(stdout.level() == ColorLevel::TrueColor);
    console::set_true_colors_enabled_stderr(stderr.level() == ColorLevel::TrueColor);
}

/// Install the handler that renders miette's diagnostics.
///
/// `--verbose` (or `RUST_BACKTRACE`, so a bug report already carries it)
/// prints the full cause chain; otherwise only the primary diagnostic
/// shows, since a source error the user did not ask for is noise more
/// often than it is the answer. The handler detects color with
/// `console-colors`, so it follows `--color` and `--no-color`, then `NO_COLOR`,
/// `FORCE_COLOR` and `TERM=dumb`, like `--help` does.
fn install_diagnostic_handler(verbose: bool) {
    // Installing only fails when a handler already exists, and `main` calls
    // this once, before any report is created.
    let _ = ConsoleHandler::builder().causes(verbose).build().install();
}
