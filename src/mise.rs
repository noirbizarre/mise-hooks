//! The only place that talks to Mise.
//!
//! Mise resolves its own configuration: files, precedence, templates and trust.
//! This module asks it for the result, and never reads a `mise.toml`.

use std::io;
use std::process::Command;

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
        .output()
        .map_err(|reason| match reason.kind() {
            io::ErrorKind::NotFound => Error::MiseNotFound,
            _ => Error::MiseNotStarted { reason },
        })?;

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
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    #[test]
    fn a_task_keeps_its_name_tags_and_sources() {
        let json =
            br#"[{"name": "lint", "tags": ["hook:pre-commit"], "sources": ["src/*"], "new": 1}]"#;

        assert_eq!(
            parse(json).unwrap(),
            [Task {
                name: "lint".to_owned(),
                tags: vec!["hook:pre-commit".to_owned()],
                sources: vec!["src/*".to_owned()],
            }]
        );
    }

    #[test]
    fn a_mise_without_task_tags_is_reported_as_outdated() {
        let error = parse(br#"[{"name": "lint", "sources": []}]"#).unwrap_err();

        assert!(matches!(error, Error::MiseOutdated), "{error}");
    }

    #[test]
    fn unreadable_output_is_an_error() {
        let error = parse(b"not json").unwrap_err();

        assert!(matches!(error, Error::MiseOutput { .. }), "{error}");
    }
}
