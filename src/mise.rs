//! The only place that talks to Mise.
//!
//! Mise resolves its own configuration: files, precedence, templates and trust.
//! This module asks it for the result, and never reads a `mise.toml`.

use std::ffi::OsString;
use std::io;
use std::path::PathBuf;
use std::process::{Command, ExitCode};

use console_colors::{ColorLevel, ColorSupport, Source, Stream, detect_stream};
use serde::Deserialize;

use crate::error::{Error, Result};

/// The Mise environment every hook runs in, and the only one.
pub(crate) const ENVIRONMENT: &str = "hooks";

/// The first Mise release with task tags.
pub(crate) const MINIMUM_VERSION: &str = "2026.11.2";

/// A task, as Mise resolves it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Task {
    pub(crate) name: String,
    pub(crate) tags: Vec<String>,
    pub(crate) sources: Vec<String>,
    /// Where the task runs, and where its sources start from.
    pub(crate) dir: PathBuf,
}

/// The fields read from `mise tasks ls --json`. Mise adds fields regularly, so
/// unknown ones are ignored.
#[derive(Deserialize)]
struct RawTask {
    name: String,
    /// Absent before [`MINIMUM_VERSION`], and never omitted since.
    tags: Option<Vec<String>>,
    #[serde(default)]
    sources: Vec<String>,
    /// Empty when absent, which is the project itself.
    #[serde(default)]
    dir: PathBuf,
}

/// List the project's tasks in the hooks environment.
pub(crate) fn tasks() -> Result<Vec<Task>> {
    let output = Command::new("mise")
        // `--env` replaces `MISE_ENV`, which is wanted: an environment left in
        // the user's shell must not change what a hook runs.
        // Mise accepts an environment without a configuration file.
        .args(["--env", ENVIRONMENT, "tasks", "ls", "--json"])
        // A task can be hidden from the usual listing and still be a hook.
        .arg("--hidden")
        // Hooks depend on the project alone, so a team shares the same ones.
        .arg("--no-global")
        // This output is read below, and styles would split the text to find.
        // Removed too, because Mise can give it priority over `NO_COLOR`.
        .env("NO_COLOR", "1")
        .env_remove("CLICOLOR_FORCE")
        .output()
        .map_err(not_started)?;

    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr);
        // Mise releases older than the flag reject it before anything else.
        if message.contains("unexpected argument '--no-global'") {
            return Err(Error::MiseOutdated);
        }
        return Err(Error::MiseFailed {
            message: message.trim().to_owned(),
        });
    }

    parse(&output.stdout)
}

/// What Mise expects between two tasks.
pub(crate) const SEPARATOR: &str = ":::";

/// One task to run, with its arguments.
#[derive(Debug)]
pub(crate) struct Invocation<'a> {
    pub(crate) task: &'a str,
    pub(crate) args: Vec<String>,
}

/// Run the tasks, and return the exit code of Mise.
///
/// One call for all of them: Mise orders them, shares their dependencies and
/// runs them in parallel.
pub(crate) fn run(
    tasks: &[Invocation],
    force: bool,
    variables: &[(&str, Option<OsString>)],
) -> Result<ExitCode> {
    let mut command = Command::new("mise");
    command
        .args(["--env", ENVIRONMENT, "run"])
        // One commit attempt shows every problem, not only the first.
        .arg("--continue-on-error");
    if force {
        command.arg("--force");
    }
    for (index, task) in tasks.iter().enumerate() {
        if index > 0 {
            command.arg(SEPARATOR);
        }
        command.arg(task.task).args(&task.args);
    }
    let color = color_variables(detect_stream(Stream::Stdout));
    for (name, value) in variables.iter().chain(&color) {
        match value {
            Some(value) => command.env(name, value),
            None => command.env_remove(name),
        };
    }

    let status = command.status().map_err(not_started)?;
    // No code means that a signal stopped Mise.
    let code = status.code().and_then(|code| u8::try_from(code).ok());
    Ok(match code {
        Some(code) => ExitCode::from(code),
        None => ExitCode::FAILURE,
    })
}

/// The variables that make Mise and the tasks follow an explicit color choice.
///
/// Mise has no color option and ignores `FORCE_COLOR`, so it would otherwise
/// not always agree with `mh`. `None` removes the variable.
fn color_variables(support: ColorSupport) -> Vec<(&'static str, Option<OsString>)> {
    match support.source() {
        Source::Choice
        | Source::NoColor
        | Source::ForceColor
        | Source::CliColorForce
        | Source::CliColorDisabled => {}
        // The user chose nothing, and each tool knows best what its output is.
        _ => return Vec::new(),
    }
    if !support.has_color() {
        return vec![
            ("NO_COLOR", Some("1".into())),
            // Some tools give them priority over `NO_COLOR`.
            ("FORCE_COLOR", None),
            ("CLICOLOR_FORCE", None),
        ];
    }

    let mut variables = vec![("CLICOLOR_FORCE", Some("1".into()))];
    // `--color` wins over the variables, which the tasks would still receive.
    if support.source() == Source::Choice {
        // `FORCE_COLOR` also sets a maximum, so a lower number would remove
        // colors that the terminal has.
        let level = match support.level() {
            ColorLevel::TrueColor => "3",
            ColorLevel::Ansi256 => "2",
            ColorLevel::None | ColorLevel::Ansi8 | ColorLevel::Ansi16 => "1",
        };
        variables.extend([
            ("FORCE_COLOR", Some(level.into())),
            ("MISE_COLOR", Some("1".into())),
            ("NO_COLOR", None),
        ]);
    }
    variables
}

fn not_started(reason: io::Error) -> Error {
    match reason.kind() {
        io::ErrorKind::NotFound => Error::MiseNotFound,
        _ => Error::MiseNotStarted { reason },
    }
}

fn parse(json: &[u8]) -> Result<Vec<Task>> {
    let tasks: Vec<RawTask> =
        serde_json::from_slice(json).map_err(|reason| Error::MiseOutput { reason })?;

    tasks
        .into_iter()
        .map(|task| {
            Ok(Task {
                name: task.name,
                // Without this, an old Mise would look like a project without
                // hooks, and every check would be skipped in silence.
                tags: task.tags.ok_or(Error::MiseOutdated)?,
                sources: task.sources,
                dir: task.dir,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    #[test]
    fn a_task_keeps_the_metadata_that_hooks_need() {
        let json =
            br#"[{"name": "lint", "tags": ["hook:pre-commit"], "sources": ["src/*"], "dir": "/repo", "new": 1}]"#;

        assert_eq!(
            parse(json).unwrap(),
            [Task {
                name: "lint".to_owned(),
                tags: vec!["hook:pre-commit".to_owned()],
                sources: vec!["src/*".to_owned()],
                dir: PathBuf::from("/repo"),
            }]
        );
    }

    #[test]
    fn a_mise_without_task_tags_is_reported_as_outdated() {
        let error = parse(br#"[{"name": "lint", "sources": [], "dir": "/repo"}]"#).unwrap_err();

        assert!(matches!(error, Error::MiseOutdated), "{error}");
    }

    #[test]
    fn unreadable_output_is_an_error() {
        let error = parse(b"not json").unwrap_err();

        assert!(matches!(error, Error::MiseOutput { .. }), "{error}");
    }
}
