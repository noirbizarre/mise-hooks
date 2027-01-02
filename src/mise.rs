//! The only place that talks to Mise.
//!
//! Mise resolves its own configuration: files, precedence, templates and trust.
//! This module asks it for the result, and never reads a `mise.toml`.

use std::collections::HashSet;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, SystemTime};

use console_colors::{ColorLevel, ColorSupport, Source, Stream, detect_stream};
use serde::Deserialize;
use serde_json::Value;
use tempfile::{NamedTempFile, TempPath};

use crate::error::{Error, Result};
use crate::progress::{Event, Events, Status};

/// The Mise environment every hook runs in, and the only one.
pub(crate) const ENVIRONMENT: &str = "hooks";

/// The first Mise release that tells when each task starts and ends.
///
/// Older releases run the tasks, but a long run would look like a blocked one.
pub(crate) const MINIMUM_VERSION: &str = "2027.1.0";

/// A task, as Mise resolves it.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Task {
    pub(crate) name: String,
    pub(crate) tags: Vec<String>,
    pub(crate) sources: Vec<String>,
    /// Where the task runs, and where its sources start from.
    pub(crate) dir: PathBuf,
    /// Mise does not tell when it starts or ends.
    pub(crate) unobserved: bool,
    /// It uses the terminal directly, for example to ask a question.
    pub(crate) direct: bool,
    /// The tasks that Mise runs with it, when their names are given as is.
    pub(crate) linked: Vec<String>,
}

/// The fields read from `mise tasks ls --json`. Mise adds fields regularly, so
/// unknown ones are ignored.
#[derive(Deserialize)]
struct RawTask {
    name: String,
    /// Absent before Mise 2026.11.2, and never omitted since.
    tags: Option<Vec<String>>,
    #[serde(default)]
    sources: Vec<String>,
    /// Empty when absent, which is the project itself.
    #[serde(default)]
    dir: PathBuf,
    #[serde(default)]
    quiet: bool,
    /// A boolean, or the name of the stream to hide.
    #[serde(default)]
    silent: Value,
    #[serde(default)]
    raw: bool,
    #[serde(default)]
    interactive: bool,
    #[serde(default)]
    depends: Vec<Value>,
    #[serde(default)]
    depends_post: Vec<Value>,
    /// Commands, and tasks to run between them.
    #[serde(default)]
    run: Vec<Value>,
}

impl RawTask {
    /// The names of the tasks in `depends`, `depends_post` and `run`.
    fn linked(&self) -> Vec<String> {
        let dependencies = self.depends.iter().chain(&self.depends_post);
        // A dependency with arguments is a list that starts with the name.
        let dependencies = dependencies.map(|entry| entry.get(0).unwrap_or(entry));
        let steps = self.run.iter().flat_map(|entry| {
            let several = entry.get("tasks").and_then(Value::as_array);
            entry
                .get("task")
                .into_iter()
                .chain(several.into_iter().flatten())
        });
        dependencies
            .chain(steps)
            .filter_map(Value::as_str)
            .map(|name| self.resolve(name))
            .collect()
    }

    /// The full name of a task that this one names.
    ///
    /// Mise lists `//api:lint` with its dependencies as they are written, such as
    /// `prep` or `:prep` for `//api:prep`.
    fn resolve(&self, name: &str) -> String {
        let project = self
            .name
            .starts_with("//")
            .then(|| self.name.split_once(':'))
            .flatten();
        match project {
            Some((project, _)) if !name.starts_with("//") => {
                format!("{project}:{}", name.trim_start_matches(':'))
            }
            _ => name.to_owned(),
        }
    }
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
        // In a monorepo, Mise otherwise leaves out the projects below this one,
        // and their checks would be skipped in silence. No effect elsewhere.
        .arg("--all")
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

/// How to run the tasks.
#[derive(Debug)]
pub(crate) struct Options<'a> {
    /// Run the tasks that Mise considers up to date.
    pub(crate) force: bool,
    /// Let Mise write on the terminal while the tasks run.
    pub(crate) live: bool,
    /// What the tasks read. `None` removes the variable.
    pub(crate) variables: &'a [(&'static str, Option<OsString>)],
}

/// Fail unless Mise reports the progress of the tasks.
pub(crate) fn require_progress() -> Result<()> {
    let output = Command::new("mise")
        .arg("--version")
        .output()
        .map_err(not_started)?;
    let output = String::from_utf8_lossy(&output.stdout);
    // A version that cannot be read is not proof of an old Mise.
    match (parse_version(&output), parse_version(MINIMUM_VERSION)) {
        (Some(found), Some(required)) if found < required => Err(Error::MiseOutdated),
        _ => Ok(()),
    }
}

/// The numbers of a version such as `2027.1.0 linux-x64 (2027-01-01)`.
fn parse_version(version: &str) -> Option<(u32, u32, u32)> {
    let mut parts = version.split_whitespace().next()?.splitn(3, '.');
    let year = parts.next()?.parse().ok()?;
    let month = parts.next()?.parse().ok()?;
    // Builds from source add a suffix, such as `0-DEBUG`.
    let patch = parts.next()?.split('-').next()?.parse().ok()?;
    Some((year, month, patch))
}

/// A run in progress.
#[derive(Debug)]
pub(crate) struct Run {
    child: Child,
    events: Events,
    /// Where Mise writes its report when it ends.
    report: TempPath,
    /// The standard error of Mise, unless it goes to the terminal.
    messages: Option<NamedTempFile>,
    started: SystemTime,
}

/// What [`Run::next`] waited for.
#[derive(Debug)]
pub(crate) enum Step {
    /// A task started or ended.
    Event(Event),
    /// Nothing happened for a moment.
    Idle,
    /// Mise ended, with this code unless a signal stopped it.
    Ended(Option<i32>),
}

/// Start the tasks.
///
/// One call for all of them: Mise orders them, shares their dependencies and
/// runs them in parallel.
pub(crate) fn start(tasks: &[Invocation], options: &Options) -> Result<Run> {
    let temporary = |reason| Error::RunFiles { reason };
    // Closed here: Mise replaces the file, which Windows refuses while it is open.
    let report = NamedTempFile::with_prefix("mh-report-")
        .map_err(temporary)?
        .into_temp_path();
    let messages = if options.live {
        None
    } else {
        Some(NamedTempFile::with_prefix("mh-messages-").map_err(temporary)?)
    };

    let mut command = Command::new("mise");
    command
        .args(["--env", ENVIRONMENT, "run"])
        // One commit attempt shows every problem, not only the first.
        .arg("--continue-on-error")
        // Not `silent`, which also hides the start and the end of the tasks.
        .args(["--output", "prefix"])
        .arg("--report-file")
        .arg(&report)
        // The output of each task, whole and apart from the others.
        .env("MISE_TASK_LOGS", "1")
        // Left in the user's shell, they would hide the progress of every task.
        .env("MISE_QUIET", "0")
        .env("MISE_TASK_QUIET", "0");
    if options.force {
        command.arg("--force");
    }
    for (index, task) in tasks.iter().enumerate() {
        if index > 0 {
            command.arg(SEPARATOR);
        }
        command.arg(task.task).args(&task.args);
    }
    let color = color_variables(detect_stream(Stream::Stdout));
    for (name, value) in options.variables.iter().chain(&color) {
        match value {
            Some(value) => command.env(name, value),
            None => command.env_remove(name),
        };
    }
    if let Some(messages) = &messages {
        // A file rather than a pipe: nobody has to read it while Mise runs.
        command
            .stdout(Stdio::null())
            .stderr(messages.reopen().map_err(temporary)?);
    }

    // Before the start, so that the end of a task is never earlier.
    let started = SystemTime::now();
    let (events, child) = Events::spawn(command).map_err(not_started)?;
    Ok(Run {
        child,
        events,
        report,
        messages,
        started,
    })
}

impl Run {
    /// Wait for a short time at most, so that the caller can show the time.
    pub(crate) fn next(&mut self) -> Result<Step> {
        if let Some(event) = self.events.next() {
            return Ok(Step::Event(event));
        }
        Ok(match self.child.try_wait().map_err(not_started)? {
            Some(status) => Step::Ended(status.code()),
            None => Step::Idle,
        })
    }

    /// How each task ended, in the order they started. `None` when Mise did not
    /// write its report, or not the expected one.
    pub(crate) fn report(&self) -> Option<Vec<TaskReport>> {
        let content = fs::read(&self.report).ok()?;
        parse_report(&content)
    }

    /// What Mise and the tasks wrote on the standard error.
    pub(crate) fn messages(&self) -> String {
        let content = self.messages.as_ref().map(|file| fs::read(file.path()));
        let content = content.and_then(io::Result::ok).unwrap_or_default();
        String::from_utf8_lossy(&content).into_owned()
    }

    /// Everything that `task` wrote during this run.
    pub(crate) fn log(&self, task: &str) -> Option<String> {
        // Mise writes some file systems' times with less precision than the clock.
        const PRECISION: Duration = Duration::from_millis(20);

        let output = Command::new("mise")
            .args(["--env", ENVIRONMENT, "tasks", "log", "--path", task])
            .stderr(Stdio::null())
            .output()
            .ok()?;
        let path = String::from_utf8(output.stdout).ok()?;
        let path = path.trim_end_matches(['\r', '\n']);
        // Mise keeps the log of an earlier run when a command cannot start. It
        // would show the wrong problem.
        let modified = fs::metadata(path).ok()?.modified().ok()?;
        if modified + PRECISION < self.started {
            return None;
        }
        let content = fs::read(path).ok()?;
        Some(String::from_utf8_lossy(&content).into_owned())
    }
}

/// How a task ended.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct TaskReport {
    pub(crate) name: String,
    pub(crate) status: Status,
    pub(crate) duration: Option<Duration>,
}

fn parse_report(json: &[u8]) -> Option<Vec<TaskReport>> {
    #[derive(Deserialize)]
    struct Report {
        tasks: Vec<Entry>,
    }
    #[derive(Deserialize)]
    struct Entry {
        name: String,
        status: String,
        duration_ms: Option<u64>,
    }

    let report: Report = serde_json::from_slice(json).ok()?;
    let tasks = report.tasks.into_iter().map(|task| TaskReport {
        name: task.name,
        status: match task.status.as_str() {
            "passed" | "flaky" | "cached" => Status::Passed,
            "skipped" => Status::Skipped,
            "cancelled" => Status::Cancelled,
            "not_run" => Status::NotRun,
            // A status that a later Mise adds must not look like a success.
            _ => Status::Failed,
        },
        duration: task.duration_ms.map(Duration::from_millis),
    });
    Some(tasks.collect())
}

/// The runs that Mise recorded, to find those that end during this one.
///
/// Only for Windows, where Mise does not send the progress of the tasks.
#[derive(Debug, Default)]
pub(crate) struct History(HashSet<RecordedRun>);

#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize)]
struct RecordedRun {
    task: String,
    started_at: String,
    status: String,
}

#[cfg_attr(unix, allow(dead_code))]
impl History {
    /// The runs that ended since the last call. Empty when Mise cannot tell.
    pub(crate) fn update(&mut self) -> Vec<Event> {
        let output = Command::new("mise")
            .args(["--env", ENVIRONMENT, "tasks", "history", "--json"])
            .stderr(Stdio::null())
            .output();
        output.map_or_else(|_| Vec::new(), |output| self.add(&output.stdout))
    }

    fn add(&mut self, json: &[u8]) -> Vec<Event> {
        let runs: Vec<RecordedRun> = serde_json::from_slice(json).unwrap_or_default();
        runs.into_iter()
            .filter(|run| self.0.insert(run.clone()))
            .map(|run| Event::Finished {
                status: match run.status.as_str() {
                    "ok" | "cached" => Status::Passed,
                    "skipped" => Status::Skipped,
                    "cancelled" => Status::Cancelled,
                    _ => Status::Failed,
                },
                task: run.task,
            })
            .collect()
    }
}

/// Let the other processes run before asking again.
pub(crate) fn pause() {
    thread::sleep(Duration::from_millis(20));
}

/// The variables that make Mise and the tasks follow an explicit color choice.
///
/// Mise has no color option and ignores `FORCE_COLOR`, so it would otherwise
/// not always agree with `mh`. `None` removes the variable.
fn color_variables(support: ColorSupport) -> Vec<(&'static str, Option<OsString>)> {
    let chosen = matches!(
        support.source(),
        Source::Choice
            | Source::NoColor
            | Source::ForceColor
            | Source::CliColorForce
            | Source::CliColorDisabled
    );
    // The user chose nothing, and each tool already avoids color in a file.
    if !chosen && !support.has_color() {
        return Vec::new();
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
    // Without a choice, the output is a terminal. The tasks write to Mise, so
    // they would not find out by themselves.
    if support.source() == Source::Choice || !chosen {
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
            let hidden = task.silent == Value::Bool(true) || task.silent == "stderr";
            Ok(Task {
                unobserved: task.quiet || hidden,
                direct: task.raw || task.interactive,
                linked: task.linked(),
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
    use rstest::rstest;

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
                ..Task::default()
            }]
        );
    }

    #[test]
    fn a_task_knows_the_tasks_that_run_with_it() {
        let json = br#"[{
            "name": "all", "tags": [], "silent": "stdout", "interactive": true,
            "depends": ["a", ["b", "--fix"]], "depends_post": ["c"],
            "run": [{"task": "d"}, "echo", {"tasks": ["e", "f"]}]
        }]"#;

        let task = parse(json).unwrap().remove(0);

        assert_eq!(task.linked, ["a", "b", "c", "d", "e", "f"]);
        assert!(task.direct);
        assert!(!task.unobserved);
    }

    #[test]
    fn a_task_of_a_monorepo_knows_the_full_names_of_its_dependencies() {
        let json = br#"[{
            "name": "//services/api:test:unit", "tags": [],
            "depends": ["prep", ":db:start", "//libs/shared:build"]
        }]"#;

        let task = parse(json).unwrap().remove(0);

        assert_eq!(
            task.linked,
            [
                "//services/api:prep",
                "//services/api:db:start",
                "//libs/shared:build"
            ]
        );
    }

    #[rstest]
    #[case::release("2027.1.0 linux-x64 (2027-01-01)", Some((2027, 1, 0)))]
    #[case::source("2027.1.12-DEBUG macos-arm64", Some((2027, 1, 12)))]
    #[case::unknown("mise", None)]
    fn the_version_of_mise_is_read(
        #[case] version: &str,
        #[case] expected: Option<(u32, u32, u32)>,
    ) {
        assert_eq!(parse_version(version), expected);
    }

    #[test]
    fn a_status_that_is_not_known_is_not_a_success() {
        let json = br#"{"tasks": [
            {"name": "a", "status": "flaky", "duration_ms": 1500},
            {"name": "b", "status": "exploded", "duration_ms": null}
        ]}"#;

        let statuses: Vec<_> = parse_report(json)
            .unwrap()
            .into_iter()
            .map(|task| (task.status, task.duration))
            .collect();

        assert_eq!(
            statuses,
            [
                (Status::Passed, Some(Duration::from_millis(1500))),
                (Status::Failed, None)
            ]
        );
        assert_eq!(parse_report(b"{}"), None);
    }

    #[test]
    fn the_history_only_reports_the_new_runs() {
        let run = |task, status| {
            format!(r#"{{"task": "{task}", "started_at": "now", "status": "{status}"}}"#)
        };
        let mut history = History::default();
        history.add(format!("[{}]", run("old", "ok")).as_bytes());

        let json = format!("[{}, {}]", run("old", "ok"), run("new", "failed"));
        let events = history.add(json.as_bytes());

        assert_eq!(
            events,
            [Event::Finished {
                task: "new".to_owned(),
                status: Status::Failed
            }]
        );
        assert_eq!(history.add(json.as_bytes()), []);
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
