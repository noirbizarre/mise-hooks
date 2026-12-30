//! The error type, and the diagnostics it renders to.
//!
//! `thiserror` defines them, `miette` renders them. A diagnostic must carry the
//! two things the user does not already know: what specifically failed, and
//! what to do about it.

// Private to the binary: nothing outside this crate can name `Error`, so the
// placeholder variant below is never constructed until the project grows a real
// failure path, and `-D warnings` would otherwise reject it. Delete this once
// the variants are used.
#![allow(dead_code)]

use miette::Diagnostic;
use thiserror::Error;

use crate::tags::{Event, FilePolicy};

/// The crate's result type.
pub(crate) type Result<T> = std::result::Result<T, Error>;

/// Everything that can go wrong.
///
/// Diagnostic codes are `mise_hooks::<module>::<kind>`. A code is a public
/// identifier users grep for, so renaming one is a breaking change.
#[derive(Debug, Error, Diagnostic)]
#[non_exhaustive]
pub(crate) enum Error {
    /// Reading or writing a file failed.
    #[error("failed to access `{path}`")]
    #[diagnostic(code(mise_hooks::error::io))]
    Io {
        /// The path that could not be accessed.
        path: String,
        /// Why.
        #[source]
        source: std::io::Error,
    },

    /// A `hook:` tag names no supported event.
    #[error("task `{task}` has the unknown hook tag `{tag}`")]
    #[diagnostic(
        code(mise_hooks::tags::unknown_event),
        help(
            "use `hook:pre-commit`, `hook:commit-msg` or `hook:pre-push`; \
             to choose the files to pass, use `hook:files:staged`, `hook:files:all` or `hook:files:none`"
        )
    )]
    UnknownEvent {
        /// The task carrying the tag.
        task: String,
        /// The whole tag, as written.
        tag: String,
    },

    /// A `hook:files:` tag names no supported policy.
    #[error("task `{task}` has the unknown file tag `{tag}`")]
    #[diagnostic(
        code(mise_hooks::tags::unknown_file_policy),
        help("use `hook:files:staged`, `hook:files:all` or `hook:files:none`")
    )]
    UnknownFilePolicy {
        /// The task carrying the tag.
        task: String,
        /// The whole tag, as written.
        tag: String,
    },

    /// Two `hook:files:` tags disagree.
    #[error("task `{task}` has both `hook:files:{first}` and `hook:files:{second}`")]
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
    #[error("task `{task}` has `hook:files:{policy}` but no hook event")]
    #[diagnostic(
        code(mise_hooks::tags::file_policy_without_event),
        help(
            "add `hook:pre-commit`, `hook:commit-msg` or `hook:pre-push`, or remove `hook:files:{policy}`"
        )
    )]
    FilePolicyWithoutEvent {
        /// The task carrying the tag.
        task: String,
        /// The policy that applies to nothing.
        policy: FilePolicy,
    },

    /// A tag tries to filter files.
    #[error("task `{task}` filters files with the tag `{tag}`")]
    #[diagnostic(
        code(mise_hooks::tags::source_tag),
        help("remove the tag and declare the patterns in the task's `sources`")
    )]
    SourceTag {
        /// The task carrying the tag.
        task: String,
        /// The whole tag, as written.
        tag: String,
    },

    /// `hook:files:staged` on an event that is not about staged files.
    #[error("task `{task}` asks for staged files, which `{event}` does not provide")]
    #[diagnostic(
        code(mise_hooks::tags::staged_files_unavailable),
        help(
            "remove `hook:files:staged`: `pre-commit` already passes staged files by default, \
             and `{event}` passes none"
        )
    )]
    StagedFilesUnavailable {
        /// The task carrying the tags.
        task: String,
        /// The event without staged files.
        event: Event,
    },
}
