//! Argument types only.
//!
//! No behaviour lives here: parsing is one concern and doing the work is
//! another, and keeping them apart is what lets `build.rs` and the tests reuse
//! the argument definitions without running the program.

use std::ffi::OsString;

use clap::{Parser, Subcommand};

use crate::tags::Event;

/// A lightweight version-control hooks adapter for Mise tasks
#[derive(Debug, Parser)]
#[command(name = "mh", version, about, long_about = None)]
pub struct Cli {
    /// Increase verbosity. Repeat for more.
    #[arg(short, long, global = true, action = clap::ArgAction::Count)]
    pub verbose: u8,

    /// The subcommand to run.
    #[command(subcommand)]
    pub command: Command,
}

/// The subcommands.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// List the tasks that run on hooks, and the files they receive.
    #[command(visible_alias = "ls")]
    List {
        /// Only list the tasks of this event.
        event: Option<Event>,
    },

    /// Install the Git hooks.
    ///
    /// Hooks are installed for the current worktree when Git has a separate configuration for each one
    /// (extensions.worktreeConfig), and for the whole repository otherwise. Existing hooks keep running.
    Install {
        /// Install for the whole repository, with all its worktrees.
        #[arg(long)]
        repo: bool,
    },

    /// Remove the Git hooks that `mh install` added.
    Uninstall {
        /// Remove from the whole repository rather than from the current worktree.
        #[arg(long)]
        repo: bool,
    },

    /// Run the tasks of an event, as its Git hook does.
    ///
    /// Git hooks call this command. Use it to test your tasks on the files that are staged.
    Run {
        /// The event to run the tasks of.
        event: Event,
        /// What Git passes to the hook, such as the path of the commit message.
        #[arg(last = true)]
        args: Vec<OsString>,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    // Catches the derive mistakes that would otherwise only surface as a panic
    // the first time a user runs the binary.
    #[test]
    fn the_command_definition_is_valid() {
        Cli::command().debug_assert();
    }
}
