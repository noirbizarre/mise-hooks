//! Argument types only.
//!
//! No behaviour lives here: parsing is one concern and doing the work is
//! another, and keeping them apart is what lets `build.rs` and the tests reuse
//! the argument definitions without running the program.

use std::ffi::OsString;
use std::path::PathBuf;

use clap::builder::styling::{AnsiColor, Effects, Styles};
use clap::{Args, Parser, Subcommand, ValueEnum};
use console_colors::ColorArgs;

use crate::tags::Event;

/// The colours of `--help`. Clap's defaults are only bold and underlined.
///
/// ANSI palette colours rather than RGB, so they follow the terminal's theme.
/// Errors keep clap's own colours.
const STYLES: Styles = Styles::styled()
    .header(AnsiColor::Yellow.on_default().effects(Effects::BOLD))
    .usage(AnsiColor::Yellow.on_default().effects(Effects::BOLD))
    .literal(AnsiColor::Cyan.on_default().effects(Effects::BOLD))
    .placeholder(AnsiColor::Magenta.on_default());

/// A lightweight version-control hooks adapter for Mise tasks
#[derive(Debug, Parser)]
#[command(
    name = "mh",
    version,
    about,
    long_about = None,
    styles = STYLES,
    // `wrap_help` follows the terminal's width; very long lines are hard to read.
    max_term_width = 100,
)]
pub struct Cli {
    /// Show the output of the tasks while they run, and the causes of errors.
    #[arg(short, long, global = true, action = clap::ArgAction::Count)]
    pub verbose: u8,

    /// The `--color` and `--no-color` options.
    #[command(flatten)]
    pub color: ColorArgs,

    /// The options of `mh run`, which is the default subcommand.
    #[command(flatten)]
    pub run: Run,

    /// The subcommand to run.
    // Not `args_conflicts_with_subcommands`: global options count as arguments
    // for it, so `mh --verbose list` would look for an event named `list`.
    #[command(subcommand)]
    pub command: Option<Command>,
}

/// What to run, and on which files.
#[derive(Debug, Args)]
pub struct Run {
    /// The event to run the tasks of. By default, the tasks of all the events, once each.
    pub event: Option<Event>,
    /// Run the tasks on all the files that Git tracks, rather than on the staged files.
    #[arg(short, long)]
    pub all: bool,
    /// What Git passes to the hook, such as the path of the commit message.
    #[arg(last = true, requires = "event")]
    pub args: Vec<OsString>,
}

impl Run {
    /// Whether the command line has one of these arguments.
    pub const fn is_used(&self) -> bool {
        // `args` needs an event, so it is never alone.
        self.event.is_some() || self.all
    }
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

    /// Install the Git hooks of the events that have tasks.
    ///
    /// The hooks of the other events are removed. Run it again after you change the hook tags.
    /// Hooks are installed for the current worktree when Git has a separate configuration for each one
    /// (extensions.worktreeConfig), and for the whole repository otherwise. Existing hooks keep running.
    Install {
        /// Only install the hooks of these events, among the ones that have tasks.
        #[arg(value_name = "EVENT")]
        events: Vec<Event>,
        /// Do not install the hooks of these events.
        #[arg(long, value_name = "EVENT", num_args = 1.., conflicts_with = "events")]
        exclude: Vec<Event>,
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

    /// Run the tasks of an event or of all of them. This is the default command.
    ///
    /// Git hooks call this command. Use it to test your tasks on the files that are staged, or on all the
    /// files with `--all`. `mh pre-commit` is the same as `mh run pre-commit`.
    Run(Run),

    /// Run one of the usual checks of a repository.
    ///
    /// Use it as the command of a Mise task. mise-hooks does not run a check that no task declares.
    Check {
        /// The check to run.
        #[command(subcommand)]
        check: Check,
    },
}

/// The checks.
#[derive(Debug, Subcommand)]
pub enum Check {
    /// Check that files end with one newline, without blank lines before it.
    EndOfFile {
        #[command(flatten)]
        content: Content,
    },

    /// Find spaces and tabs at the end of lines.
    ///
    /// The two spaces that make a line break in Markdown files are allowed.
    TrailingWhitespace {
        #[command(flatten)]
        content: Content,
    },

    /// Check that all the lines of a file end in the same way.
    LineEndings {
        /// The line ending to require.
        #[arg(long, value_enum, default_value_t)]
        ending: Ending,
        #[command(flatten)]
        content: Content,
    },

    /// Find the UTF-8 byte order marks at the beginning of files.
    ByteOrderMarker {
        #[command(flatten)]
        content: Content,
    },

    /// Find the conflict markers that a merge left in files.
    Conflicts {
        #[command(flatten)]
        files: Files,
    },

    /// Find the files that are larger than a limit.
    ///
    /// The size is the one that Git stores, so a file in Git LFS only counts as its pointer.
    LargeFiles {
        /// The largest size allowed, in KiB.
        #[arg(long, value_name = "KIB", default_value_t = 500)]
        max_size: u64,
        #[command(flatten)]
        files: Files,
    },

    /// Refuse a commit that adds a submodule. Existing submodules are allowed.
    NewSubmodules,

    /// Refuse to commit directly to protected branches.
    ///
    /// Only checks during a Git hook: CI also runs on these branches, after the merge.
    Branch {
        /// A protected branch, or a pattern such as `release/*`. Repeat for more.
        #[arg(long = "branch", value_name = "GLOB", default_values = ["main", "master"])]
        branches: Vec<String>,
    },
}

/// The line endings to require.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, ValueEnum)]
pub enum Ending {
    /// The most frequent one of each file.
    #[default]
    Auto,
    /// Unix.
    Lf,
    /// Windows.
    Crlf,
}

/// The options of a check that can correct files.
#[derive(Debug, Args)]
pub struct Content {
    /// Correct the files on disk. The check still fails, because the corrections are not staged.
    #[arg(long)]
    pub fix: bool,
    #[command(flatten)]
    pub files: Files,
}

/// The files that a check reads.
#[derive(Debug, Args)]
pub struct Files {
    /// The files to check. By default, all the files that Git tracks in the current directory.
    #[arg(value_name = "FILE")]
    pub paths: Vec<PathBuf>,
    /// Files to leave out, with the syntax of `.gitignore`. Repeat for more.
    #[arg(long, value_name = "GLOB")]
    pub exclude: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;
    use pretty_assertions::assert_eq;
    use rstest::rstest;

    // Catches the derive mistakes that would otherwise only surface as a panic
    // the first time a user runs the binary.
    #[test]
    fn the_command_definition_is_valid() {
        Cli::command().debug_assert();
    }

    #[rstest]
    #[case::nothing(&[], None, false, &[])]
    #[case::event(&["pre-commit"], Some(Event::PreCommit), false, &[])]
    #[case::short(&["-a"], None, true, &[])]
    #[case::long(&["--all"], None, true, &[])]
    #[case::all_then_event(&["-a", "pre-push"], Some(Event::PrePush), true, &[])]
    #[case::event_then_all(&["pre-push", "-a"], Some(Event::PrePush), true, &[])]
    #[case::hook_arguments(&["commit-msg", "--", "-a"], Some(Event::CommitMsg), false, &["-a"])]
    fn the_run_subcommand_is_optional(
        #[case] line: &[&str],
        #[case] event: Option<Event>,
        #[case] all: bool,
        #[case] args: &[&str],
    ) {
        let parse = |prefix: &[&str]| Cli::try_parse_from([prefix, line].concat()).unwrap();

        let short = parse(&["mh"]);
        assert!(short.command.is_none());
        let Some(Command::Run(long)) = parse(&["mh", "run"]).command else {
            panic!("not the run subcommand");
        };

        for run in [short.run, long] {
            assert_eq!((run.event, run.all), (event, all));
            assert_eq!(run.args, args);
        }
    }

    #[rstest]
    #[case::repeated(&["--exclude", "pre-push", "--exclude", "post-merge"])]
    #[case::listed(&["--exclude", "pre-push", "post-merge"])]
    fn several_events_can_be_excluded(#[case] line: &[&str]) {
        let cli = Cli::try_parse_from([&["mh", "install"], line].concat()).unwrap();

        let Some(Command::Install { exclude, .. }) = cli.command else {
            panic!("not the install subcommand");
        };
        assert_eq!(exclude, [Event::PrePush, Event::PostMerge]);
    }

    #[test]
    fn events_cannot_be_both_selected_and_excluded() {
        let line = ["mh", "install", "pre-commit", "--exclude", "pre-push"];

        assert!(Cli::try_parse_from(line).is_err());
    }

    #[test]
    fn a_global_option_does_not_hide_the_subcommand() {
        let cli = Cli::try_parse_from(["mh", "--verbose", "list"]).unwrap();

        assert!(matches!(cli.command, Some(Command::List { event: None })));
        assert!(!cli.run.is_used());
    }
}
