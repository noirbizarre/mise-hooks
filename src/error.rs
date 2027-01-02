//! The error type, and the diagnostics it renders to.
//!
//! `thiserror` defines them, `miette` renders them. A diagnostic must carry the
//! two things the user does not already know: what specifically failed, and
//! what to do about it.

use miette::Diagnostic;
use miette_console::{Marked, code, command, identifier};
use thiserror::Error;

use crate::filter::VARIABLE;
use crate::mise::{ENVIRONMENT, MINIMUM_VERSION};
use crate::tags::{Event, FilePolicy};

/// The crate's result type.
pub(crate) type Result<T> = std::result::Result<T, Error>;

/// The tag that selects `policy`.
fn files_tag(policy: FilePolicy) -> Marked {
    code(format!("hook:files:{policy}"))
}

/// The names of the events, each with `prefix`.
fn events(prefix: &str) -> String {
    Event::ALL
        .map(|event| code(format!("{prefix}{event}")).to_string())
        .join(", ")
}

/// Everything that can go wrong.
///
/// Diagnostic codes are `mise_hooks::<module>::<kind>`. A code is a public
/// identifier users grep for, so renaming one is a breaking change.
#[derive(Debug, Error, Diagnostic)]
#[non_exhaustive]
pub(crate) enum Error {
    /// There is no `mise` executable.
    #[error("{} is not installed, or not in {}", command("mise"), code("PATH"))]
    #[diagnostic(
        code(mise_hooks::mise::not_found),
        help("install it, then try again"),
        url("https://mise.jdx.dev/getting-started.html")
    )]
    MiseNotFound,

    /// `mise` exists but cannot be started.
    #[error("{} could not be started: {reason}", command("mise"))]
    #[diagnostic(
        code(mise_hooks::mise::not_started),
        help("check that {} works in this directory", command("mise --version"))
    )]
    MiseNotStarted {
        /// Why.
        reason: std::io::Error,
    },

    /// Mise is older than what mise-hooks needs.
    #[error("this version of Mise is too old for mise-hooks")]
    #[diagnostic(
        code(mise_hooks::mise::outdated),
        help(
            "update Mise to {MINIMUM_VERSION} or later, for example with {}",
            command("mise self-update")
        )
    )]
    MiseOutdated,

    /// Mise reported an error, such as an invalid or untrusted file.
    // Mise's own message is the useful part, so it is shown without `--verbose`.
    #[error("Mise could not list the tasks of this project:\n{message}")]
    #[diagnostic(
        code(mise_hooks::mise::failed),
        help(
            "fix the problem, then check with {}",
            command(format!("mise --env {ENVIRONMENT} tasks ls"))
        )
    )]
    MiseFailed {
        /// What Mise wrote on its standard error.
        message: String,
    },

    /// Mise succeeded, but its output is not the expected JSON.
    #[error("the task list from Mise could not be read: {reason}")]
    #[diagnostic(
        code(mise_hooks::mise::output),
        help(
            "check the output of {}",
            command(format!("mise --env {ENVIRONMENT} tasks ls --json"))
        )
    )]
    MiseOutput {
        /// Why.
        reason: serde_json::Error,
    },

    /// Mise succeeded, but did not say how the tasks ended.
    #[error("Mise did not report the results of the tasks")]
    #[diagnostic(
        code(mise_hooks::mise::report),
        help(
            "view the output of the tasks with {}, and check that Mise is up to date",
            command("mh --verbose")
        )
    )]
    MiseReport,

    /// There is no `git` executable.
    #[error("{} is not installed, or not in {}", command("git"), code("PATH"))]
    #[diagnostic(
        code(mise_hooks::git::not_found),
        help("install it, then try again"),
        url("https://git-scm.com/downloads")
    )]
    GitNotFound,

    /// `git` exists but cannot be started.
    #[error("{} could not be started: {reason}", command("git"))]
    #[diagnostic(
        code(mise_hooks::git::not_started),
        help("check that {} works in this directory", command("git --version"))
    )]
    GitNotStarted {
        /// Why.
        reason: std::io::Error,
    },

    /// Git is older than hooks declared in its configuration.
    #[error("Git {found} does not support the hooks that mise-hooks installs")]
    #[diagnostic(
        code(mise_hooks::git::outdated),
        help("update Git to {required} or later")
    )]
    GitOutdated {
        /// The installed version.
        found: String,
        /// The first version that works.
        required: String,
    },

    /// The current directory belongs to no repository.
    #[error("this directory is not in a Git repository")]
    #[diagnostic(
        code(mise_hooks::git::not_a_repository),
        help("go to a repository, or create one with {}", command("git init"))
    )]
    NotARepository,

    /// The hooks follow the tasks, which need files on disk to be read.
    #[error("there is no worktree to read the tasks from")]
    #[diagnostic(
        code(mise_hooks::install::no_worktree),
        help(
            "run {} from a worktree of this repository",
            command("mh install --repo")
        )
    )]
    NoWorktree,

    /// Git reported an error, such as a configuration file it cannot write.
    #[error("{} failed:\n{message}", miette_console::command(.command))]
    #[diagnostic(
        code(mise_hooks::git::failed),
        help("fix the problem reported by Git, then try again")
    )]
    GitFailed {
        /// The command line.
        command: String,
        /// What Git wrote on its standard error.
        message: String,
    },

    /// The variable that selects the events has an unknown value.
    #[error("{} has the invalid value {}", code(VARIABLE), code(.value))]
    #[diagnostic(
        code(mise_hooks::filter::invalid),
        help(
            "use {}, {} or {}, with one or more events among {}, separated by commas; \
             to run every hook, unset the variable",
            code("off"),
            code("only:<events>"),
            code("skip:<events>"),
            events("")
        ),
        url(
            "https://github.com/noirbizarre/mise-hooks/blob/main/docs/git-hooks.md#skip-hooks-for-one-command"
        )
    )]
    InvalidFilter {
        /// As written.
        value: String,
    },

    /// The worktree cannot be entered.
    #[error("the directory {} could not be opened: {reason}", miette_console::path(.path))]
    #[diagnostic(
        code(mise_hooks::run::directory),
        help("check that it exists and that you can read it")
    )]
    Directory {
        /// The root of the worktree.
        path: String,
        /// Why.
        reason: std::io::Error,
    },

    /// The standard input of the hook cannot be saved for the tasks.
    #[error("what Git sent to the hook could not be saved: {reason}")]
    #[diagnostic(
        code(mise_hooks::run::push_refs),
        help("check that the temporary directory is writable and not full")
    )]
    HookInput {
        /// Why.
        reason: std::io::Error,
    },

    /// The files that receive the results of Mise cannot be created.
    #[error("the temporary files of the run could not be created: {reason}")]
    #[diagnostic(
        code(mise_hooks::run::temporary_files),
        help("check that the temporary directory is writable and not full")
    )]
    RunFiles {
        /// Why.
        reason: std::io::Error,
    },

    /// The results cannot be written.
    #[error("the results of the tasks could not be displayed: {reason}")]
    #[diagnostic(
        code(mise_hooks::run::display),
        help("check where the output of the command goes, for example a file on a full disk")
    )]
    Display {
        /// Why.
        reason: std::io::Error,
    },

    /// Tasks changed files after Git recorded their content.
    #[error("tasks modified files that are staged:\n{files}")]
    #[diagnostic(
        code(mise_hooks::run::staged_files_modified),
        help(
            "the commit would not include these changes: review them, run {}, then commit again",
            command("git add")
        )
    )]
    StagedFilesModified {
        /// The paths, one per line.
        files: String,
    },

    /// A task asks to include its changes, but never runs on `pre-commit`.
    #[error("task {} has the tag {}, but does not run on {}", identifier(.task), code("hook:include-changes"), code("pre-commit"))]
    #[diagnostic(
        code(mise_hooks::tags::include_changes_without_effect),
        help("add {}, or remove the tag", code("hook:pre-commit"))
    )]
    IncludeChangesWithoutEffect {
        /// The task that carries the tag.
        task: String,
    },

    /// Tasks changed files during a run on all the files.
    #[error("tasks modified files:\n{files}")]
    #[diagnostic(
        code(mise_hooks::run::files_modified),
        help(
            "review these changes, then run {} to include them in a commit",
            command("git add")
        )
    )]
    FilesModified {
        /// The paths, one per line.
        files: String,
    },

    /// The list of files to check again cannot be read or written.
    #[error("the list of files to check again, {}, is not accessible: {reason}", miette_console::path(.path))]
    #[diagnostic(
        code(mise_hooks::run::recheck),
        help("check that you can write in the Git directory")
    )]
    Recheck {
        /// The file that holds the list.
        path: String,
        /// Why.
        reason: std::io::Error,
    },

    /// A path that Mise would change.
    #[error("the name of {} is not valid UTF-8, so task {} cannot receive it", miette_console::path(.path), identifier(.task))]
    #[diagnostic(
        code(mise_hooks::run::path_not_utf8),
        help("rename the file, or use {} for this task", code("hook:files:none"))
    )]
    PathNotUtf8 {
        /// The task that asks for the file.
        task: String,
        /// The path, with replacement characters.
        path: String,
    },

    /// A check found problems that it can correct. They are on the standard output.
    #[error("problems found in the files: {count}")]
    #[diagnostic(
        code(mise_hooks::check::incorrect),
        help("correct them, or run the same command with {}", code("--fix"))
    )]
    Incorrect {
        /// How many.
        count: usize,
    },

    /// A check corrected files. Their problems are on the standard output.
    #[error("files corrected: {count}")]
    #[diagnostic(
        code(mise_hooks::check::corrected),
        help("review the changes, then run {}", command("git add"))
    )]
    Corrected {
        /// How many.
        count: usize,
    },

    /// A file cannot be corrected.
    #[error("the file {} could not be corrected: {reason}", miette_console::path(.path))]
    #[diagnostic(
        code(mise_hooks::check::unwritable),
        help(
            "check that you can write it, or leave it out with {}",
            code("--exclude")
        )
    )]
    Unwritable {
        /// The file.
        path: String,
        /// Why.
        reason: std::io::Error,
    },

    /// A check found conflict markers. Their lines are on the standard output.
    #[error("conflict markers left in the files: {count}")]
    #[diagnostic(
        code(mise_hooks::check::conflicts),
        help("resolve the conflicts, then run {}", command("git add"))
    )]
    ConflictMarkers {
        /// How many.
        count: usize,
    },

    /// A check found files above the limit. They are on the standard output.
    #[error("files larger than {limit} KiB: {count}")]
    #[diagnostic(
        code(mise_hooks::check::large_files),
        help(
            "remove them from the commit with {}, store them with Git LFS, or change {} or {} in the task",
            command("git rm --cached"),
            code("--max-size"),
            code("--exclude")
        )
    )]
    LargeFiles {
        /// How many.
        count: usize,
        /// In KiB.
        limit: u64,
    },

    /// The commit adds submodules. They are on the standard output.
    #[error("new submodules in the commit: {count}")]
    #[diagnostic(
        code(mise_hooks::check::new_submodules),
        help(
            "run {} for each one, and check {}",
            command("git rm --cached <path>"),
            code(".gitmodules")
        )
    )]
    NewSubmodules {
        /// How many.
        count: usize,
    },

    /// The current branch only accepts changes from other branches.
    #[error("the branch {} is protected from direct commits", identifier(.branch))]
    #[diagnostic(
        code(mise_hooks::check::branch),
        help(
            "create another branch with {}, then commit again",
            command("git switch --create <name>")
        )
    )]
    ProtectedBranch {
        /// The current branch.
        branch: String,
    },

    /// A path given to a check is not in the index.
    #[error("Git does not track {}", miette_console::path(.path))]
    #[diagnostic(
        code(mise_hooks::check::not_tracked),
        help("correct the path, or add the file with {}", command("git add"))
    )]
    NotTracked {
        /// As Git wrote it.
        path: String,
    },

    /// A file cannot be checked.
    #[error("the file {} could not be read: {reason}", miette_console::path(.path))]
    #[diagnostic(
        code(mise_hooks::check::unreadable),
        help(
            "check that you can read it, or leave it out with {}",
            code("--exclude")
        )
    )]
    Unreadable {
        /// The file.
        path: String,
        /// Why.
        reason: std::io::Error,
    },

    /// A value of `--exclude` is not a pattern.
    #[error("{} is not a valid pattern: {reason}", code(.pattern))]
    #[diagnostic(
        code(mise_hooks::check::invalid_exclude),
        help(
            "correct the value of {}, which has the syntax of {}",
            code("--exclude"),
            code(".gitignore")
        )
    )]
    InvalidExclude {
        /// As written.
        pattern: String,
        /// Why.
        reason: ignore::Error,
    },

    /// A value of `--branch` is not a pattern.
    #[error("{} is not a valid pattern: {reason}", code(.pattern))]
    #[diagnostic(
        code(mise_hooks::check::invalid_branch),
        help(
            "correct the value of {}, for example {}",
            code("--branch"),
            code("release/*")
        )
    )]
    InvalidBranch {
        /// As written.
        pattern: String,
        /// Why.
        reason: globset::Error,
    },

    /// An entry of `sources` is not a pattern.
    #[error("task {} has the invalid source {}: {reason}", identifier(.task), code(.pattern))]
    #[diagnostic(
        code(mise_hooks::sources::invalid),
        help("correct the pattern in the {} of the task", code("sources"))
    )]
    InvalidSource {
        /// The task that declares it.
        task: String,
        /// The pattern, as written.
        pattern: String,
        /// Why.
        reason: ignore::Error,
    },

    /// A `hook:` tag names no supported event.
    #[error("task {} has the unknown hook tag {}", identifier(.task), code(.tag))]
    #[diagnostic(
        code(mise_hooks::tags::unknown_event),
        help(
            "use {} or one of {}; \
             to choose the files to pass, use {}, {} or {}",
            code("hook:always"),
            events("hook:"),
            code("hook:files:staged"),
            code("hook:files:all"),
            code("hook:files:none")
        )
    )]
    UnknownEvent {
        /// The task carrying the tag.
        task: String,
        /// The whole tag, as written.
        tag: String,
    },

    /// A `hook:files:` tag names no supported policy.
    #[error("task {} has the unknown file tag {}", identifier(.task), code(.tag))]
    #[diagnostic(
        code(mise_hooks::tags::unknown_file_policy),
        help(
            "use {}, {} or {}",
            code("hook:files:staged"),
            code("hook:files:all"),
            code("hook:files:none")
        )
    )]
    UnknownFilePolicy {
        /// The task carrying the tag.
        task: String,
        /// The whole tag, as written.
        tag: String,
    },

    /// Two `hook:files:` tags disagree.
    #[error("task {} has both {} and {}", identifier(.task), files_tag(*.first), files_tag(*.second))]
    #[diagnostic(
        code(mise_hooks::tags::conflicting_file_policies),
        help("keep only one of them; if the task extends a template, one may come from there")
    )]
    ConflictingFilePolicies {
        /// The task carrying the tags.
        task: String,
        /// The policy met first.
        first: FilePolicy,
        /// The policy that contradicts it.
        second: FilePolicy,
    },

    /// A `hook:files:` tag on a task no event triggers.
    #[error("task {} has {} but no hook event", identifier(.task), files_tag(*.policy))]
    #[diagnostic(
        code(mise_hooks::tags::file_policy_without_event),
        help("add an event tag such as {}, or remove {}", code("hook:pre-commit"), files_tag(*policy))
    )]
    FilePolicyWithoutEvent {
        /// The task carrying the tag.
        task: String,
        /// The policy that applies to nothing.
        policy: FilePolicy,
    },

    /// A `hook:types:` tag names no type that a file name can reveal.
    #[error("task {} has the unknown file type {}", identifier(.task), code(.tag))]
    #[diagnostic(
        code(mise_hooks::tags::unknown_file_type),
        help(
            "use a type that pre-commit identifies from the name of a file, such as {} or {}; \
             to select other files, declare patterns in the task's {}",
            code("hook:types:python"),
            code("hook:types:rust"),
            code("sources")
        ),
        url("https://github.com/noirbizarre/mise-hooks/blob/main/docs/hook-tags.md#type-tags")
    )]
    UnknownFileType {
        /// The task carrying the tag.
        task: String,
        /// The whole tag, as written.
        tag: String,
    },

    /// A `hook:types:` tag on a task no event triggers.
    #[error("task {} is limited to file types ({types}) but has no hook event", identifier(.task))]
    #[diagnostic(
        code(mise_hooks::tags::file_type_without_event),
        help(
            "add {}, or remove the {} tags",
            code("hook:pre-commit"),
            code("hook:types")
        )
    )]
    FileTypeWithoutEvent {
        /// The task carrying the tags.
        task: String,
        /// The types, as written.
        types: String,
    },

    /// A `hook:types:` tag that filters nothing on any event of the task.
    #[error("task {} is limited to file types ({types}), but its hooks have no files to filter", identifier(.task))]
    #[diagnostic(
        code(mise_hooks::tags::file_type_without_effect),
        help(
            "remove the {} tags, add {} to pass the tracked files of these types, \
             or run the task on {}",
            code("hook:types"),
            code("hook:files:all"),
            code("hook:pre-commit")
        )
    )]
    FileTypeWithoutEffect {
        /// The task carrying the tags.
        task: String,
        /// The types, as written.
        types: String,
    },

    /// A tag tries to filter files.
    #[error("task {} filters files with the tag {}", identifier(.task), code(.tag))]
    #[diagnostic(
        code(mise_hooks::tags::source_tag),
        help(
            "remove the tag and declare the patterns in the task's {}",
            code("sources")
        )
    )]
    SourceTag {
        /// The task carrying the tag.
        task: String,
        /// The whole tag, as written.
        tag: String,
    },

    /// `hook:files:staged` on an event that is not about staged files.
    #[error("task {} asks for staged files, which {} does not provide", identifier(.task), code(.event))]
    #[diagnostic(
        code(mise_hooks::tags::staged_files_unavailable),
        help(
            "remove {}: {} already passes staged files by default, \
             and {} passes none",
            code("hook:files:staged"),
            code("pre-commit"),
            code(event)
        )
    )]
    StagedFilesUnavailable {
        /// The task carrying the tags.
        task: String,
        /// The event without staged files.
        event: Event,
    },
}
