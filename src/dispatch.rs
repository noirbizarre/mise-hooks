//! `mh run`: from a Git event, or a user, to the tasks that Mise runs.

use std::collections::HashSet;
use std::env;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};

use tempfile::NamedTempFile;

use crate::cli::Run;
use crate::discovery::{self, HookTask};
use crate::error::{Error, Result};
use crate::filter;
use crate::git::{self, StagedFile};
use crate::mise::{self, Invocation, Step, Task};
use crate::recheck::Recheck;
use crate::report::{Display, Mode};
use crate::sources::{Location, Sources};
use crate::tags::{Event, FilePolicy};
use crate::types::FileTypes;

/// What tasks read about the event. Not `MISE_`: Mise reads those as settings.
const EVENT: &str = "MH_EVENT";
const COMMIT_MSG_FILE: &str = "MH_COMMIT_MSG_FILE";
const PUSH_REMOTE: &str = "MH_PUSH_REMOTE";
const PUSH_URL: &str = "MH_PUSH_URL";
const PUSH_REFS_FILE: &str = "MH_PUSH_REFS_FILE";
const COMMIT_MSG_SOURCE: &str = "MH_COMMIT_MSG_SOURCE";
const COMMIT_MSG_OBJECT: &str = "MH_COMMIT_MSG_OBJECT";
const REBASE_UPSTREAM: &str = "MH_REBASE_UPSTREAM";
const REBASE_BRANCH: &str = "MH_REBASE_BRANCH";
const CHECKOUT_PREVIOUS_HEAD: &str = "MH_CHECKOUT_PREVIOUS_HEAD";
const CHECKOUT_NEW_HEAD: &str = "MH_CHECKOUT_NEW_HEAD";
const CHECKOUT_IS_BRANCH: &str = "MH_CHECKOUT_IS_BRANCH";
const MERGE_IS_SQUASH: &str = "MH_MERGE_IS_SQUASH";
const REWRITE_COMMAND: &str = "MH_REWRITE_COMMAND";
const REWRITE_COMMITS_FILE: &str = "MH_REWRITE_COMMITS_FILE";

/// All the variables about an event, so that none is left from another one.
const VARIABLES: [&str; 14] = [
    COMMIT_MSG_FILE,
    COMMIT_MSG_SOURCE,
    COMMIT_MSG_OBJECT,
    PUSH_REMOTE,
    PUSH_URL,
    PUSH_REFS_FILE,
    REBASE_UPSTREAM,
    REBASE_BRANCH,
    CHECKOUT_PREVIOUS_HEAD,
    CHECKOUT_NEW_HEAD,
    CHECKOUT_IS_BRANCH,
    MERGE_IS_SQUASH,
    REWRITE_COMMAND,
    REWRITE_COMMITS_FILE,
];

/// The same as `--verbose`, for the hooks, which Git starts without options.
const VERBOSE: &str = "MH_VERBOSE";

/// The event of the hook that started this process, through one of its tasks.
pub(crate) fn current_event() -> Option<Event> {
    Event::parse(env::var_os(EVENT)?.to_str()?)
}

/// Run the tasks of an event, or of all of them, and return the exit code of Mise.
pub(crate) fn run(options: &Run, verbose: bool) -> Result<ExitCode> {
    let result = dispatch(options, verbose);
    let failed = !matches!(result, Ok((_, false)));
    // Git reports the failure like any other, and the user could believe that
    // the merge or the checkout did not happen.
    if let Some(event) = options.event
        && event.is_after_the_operation()
        && failed
    {
        eprintln!(
            "mise-hooks: {event} failed after Git completed the operation, which is not undone"
        );
    }
    result.map(|(code, _)| code)
}

/// The exit code, and whether a task failed.
fn dispatch(options: &Run, verbose: bool) -> Result<(ExitCode, bool)> {
    let event = options.event;
    // First, so that a user can still commit when Mise or its configuration is
    // what does not work.
    let events = filter::allowed(&event.map_or_else(|| Event::ALL.to_vec(), |event| vec![event]))?;
    if events.is_empty() {
        return Ok((ExitCode::SUCCESS, false));
    }

    let root = git::worktree()?;
    let context = Context::new(event, &options.args, &root)?;
    // Everything below is relative to the worktree. Git already starts hooks
    // there, but a user can run this command from any directory.
    env::set_current_dir(&root).map_err(|reason| Error::Directory {
        path: root.display().to_string(),
        reason,
    })?;

    let all = mise::tasks()?;
    let direct = names_of_direct_tasks(&all);
    let hooks = discovery::hook_tasks(all)?;
    let tasks = match event {
        Some(event) => discovery::for_event(&hooks, event),
        None => {
            let selection = discovery::for_events(&hooks, &events);
            for task in selection.without_message {
                eprintln!(
                    "mise-hooks: {} skipped, because there is no commit message to check",
                    task.name
                );
            }
            for task in selection.without_operation {
                eprintln!(
                    "mise-hooks: {} skipped, because only a Git operation triggers it",
                    task.name
                );
            }
            selection.tasks
        }
    };
    // The usual case for most events: do not ask Git for anything.
    if tasks.is_empty() {
        return Ok((nothing_to_run(options), false));
    }

    let files = Files::read(options, &tasks)?;
    let mut invocations = Vec::new();
    let mut observed = Vec::new();
    let mut includable = HashSet::new();
    for (task, policy) in tasks {
        let filter = Filter::new(task, &root)?;
        if let Some(args) = arguments(event, task, policy, &files, &filter, &root)? {
            // `--all` is not about a commit, and neither is a run without an event.
            if !options.all && event.is_some_and(|event| task.includes_changes(event)) {
                let paths = files.candidates.iter().map(|file| file.path.as_path());
                includable.extend(paths.filter(|path| filter.concerns(path)));
            }
            invocations.push(Invocation {
                task: &task.name,
                args,
            });
            observed.push((task.name.as_str(), !task.unobserved));
        }
    }
    if invocations.is_empty() {
        return Ok((nothing_to_run(options), false));
    }
    mise::require_progress()?;
    // Before the tasks, which also make files differ from the index.
    keep_fully_staged(&mut includable)?;

    let before = Snapshot::take(&files.candidates);
    let candidates: Vec<_> = files
        .candidates
        .iter()
        .map(|file| file.path.clone())
        .collect();
    // A push has no list of files: its tasks run for the whole project.
    let checked = (options.all || has_filters(event)).then_some(candidates.as_slice());
    let recheck = Recheck::start(&events, checked)?;
    // The message is not among the sources, so Mise would consider a task up to
    // date when only the message changed.
    let force = event.is_some_and(Event::has_message) || recheck.needed;
    // A question that a task asks must stay visible, so the display leaves the
    // terminal to the tasks.
    let direct = observed.iter().any(|(name, _)| direct.contains(*name));
    let mut mise_options = mise::Options {
        force,
        live: verbose || is_verbose() || direct,
        variables: &context.variables,
    };
    let mut outcome = follow(&invocations, &mise_options, &observed)?;

    // Reported even when a task failed: a formatter often does both.
    let mut modified = before.modified(&files.candidates)?;
    let can_include = |path: &PathBuf| includable.contains(path.as_path()) && is_file(path);
    if !modified.is_empty() && !outcome.interrupted && modified.iter().all(can_include) {
        eprintln!(
            "mise-hooks: tasks modified staged files, and run again to check the result:\n{}",
            lines(&modified)
        );
        // A task may have read a file before another one changed it. Mise would
        // consider it up to date, and the commit would contain an unchecked file.
        mise_options.force = true;
        let before = Snapshot::take(&files.candidates);
        outcome = follow(&invocations, &mise_options, &observed)?;
        let changed = before.changed(&files.candidates);
        if outcome.failed || outcome.interrupted || !changed.is_empty() {
            modified.extend(changed);
            modified.sort();
            modified.dedup();
        } else {
            // Only now, so that a commit that stops leaves the index as it was.
            git::stage(&modified)?;
            eprintln!(
                "mise-hooks: changes included in the commit:\n{}",
                lines(&modified)
            );
            modified.clear();
        }
    }
    recheck.finish(&modified)?;
    if !modified.is_empty() {
        let files = lines(&modified);
        return Err(if options.all {
            Error::FilesModified { files }
        } else {
            Error::StagedFilesModified { files }
        });
    }
    Ok((outcome.code, outcome.failed))
}

/// The paths, one per line.
fn lines(paths: &[PathBuf]) -> String {
    paths
        .iter()
        .map(|path| format!("  {}", path.display()))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Remove the files whose changes cannot all go in the commit.
fn keep_fully_staged(files: &mut HashSet<&Path>) -> Result<()> {
    // The usual case: do not ask Git for anything.
    if files.is_empty() {
        return Ok(());
    }
    if git::commits_paths() {
        files.clear();
        return Ok(());
    }
    // The user left the other changes of these files out of the commit.
    for path in git::unstaged_files()? {
        files.remove(path.as_path());
    }
    Ok(())
}

/// How a run of Mise ended.
struct Outcome {
    code: ExitCode,
    /// Whether a task failed.
    failed: bool,
    /// Whether the user or the system stopped it.
    interrupted: bool,
}

/// Set when the user presses Ctrl+C.
static INTERRUPTED: AtomicBool = AtomicBool::new(false);

/// Run the tasks and display them, until Mise ends.
fn follow(
    invocations: &[Invocation],
    options: &mise::Options,
    observed: &[(&str, bool)],
) -> Result<Outcome> {
    let display_error = |reason| Error::Display { reason };

    // The terminal also interrupts Mise, which stops the tasks and reports them.
    // A handler rather than ignoring the signal, which the tasks would inherit.
    // Without it `mh` only loses the results, so a failure is not an error.
    // It is also one on a second run, which keeps the first handler.
    let _ = ctrlc::set_handler(|| INTERRUPTED.store(true, Ordering::Relaxed));
    let mut run = mise::start(invocations, options)?;
    let mut display = Display::new(Mode::detect(options.live), observed.iter().copied());
    let code = loop {
        match run.next()? {
            // The tasks go on when the output is closed, for example by `head`.
            Step::Event(event) => drop(display.update(event, &run)),
            Step::Idle => drop(display.tick()),
            Step::Ended(code) => break code,
        }
    };

    let failed = code != Some(0);
    let report = run.report();
    if report.is_none() && !failed {
        return Err(Error::MiseReport);
    }
    display
        .finish(&report.unwrap_or_default(), failed, &run)
        .or_else(|reason| match reason.kind() {
            // Nobody reads the results, and the exit code remains.
            io::ErrorKind::BrokenPipe => Ok(()),
            _ => Err(reason),
        })
        .map_err(display_error)?;

    // No code means that a signal stopped Mise.
    let interrupted = code.is_none() || INTERRUPTED.load(Ordering::Relaxed);
    let code = code.and_then(|code| u8::try_from(code).ok());
    Ok(Outcome {
        code: code.map_or(ExitCode::FAILURE, ExitCode::from),
        failed,
        interrupted,
    })
}

fn is_verbose() -> bool {
    env::var_os(VERBOSE).is_some_and(|value| !value.is_empty() && value != "0")
}

/// The tasks that use the terminal, or that run such a task.
fn names_of_direct_tasks(tasks: &[Task]) -> HashSet<String> {
    let mut direct: HashSet<String> = HashSet::new();
    loop {
        let found: Vec<_> = tasks
            .iter()
            .filter(|task| !direct.contains(&task.name))
            .filter(|task| task.direct || task.linked.iter().any(|name| direct.contains(name)))
            .map(|task| task.name.clone())
            .collect();
        if found.is_empty() {
            return direct;
        }
        direct.extend(found);
    }
}

/// Succeed without a task, with a message when a user started the command.
fn nothing_to_run(options: &Run) -> ExitCode {
    // Git hooks always name their event, and most commits concern few tasks.
    if options.all {
        eprintln!("No task to run on the files of the repository.");
    } else if options.event.is_none() {
        eprintln!("No task to run on the staged files.");
    }
    ExitCode::SUCCESS
}

/// Whether the files decide which tasks run.
///
/// Only the events with staged files have a list of changes to compare with the
/// filters. Without an event, the user asks about files.
fn has_filters(event: Option<Event>) -> bool {
    event.is_none_or(Event::has_staged_files)
}

/// What Git says about the event, as environment variables.
///
/// Variables rather than arguments, which are for files, and rather than the
/// standard input, which Mise does not connect to tasks that run in parallel.
struct Context {
    variables: Vec<(&'static str, Option<OsString>)>,
    /// Deleted when dropped, so it has to outlive the tasks.
    _input: Option<NamedTempFile>,
}

impl Context {
    fn new(event: Option<Event>, args: &[OsString], root: &Path) -> Result<Self> {
        // `None` removes the variable: a hook can start another one.
        let mut variables = vec![(EVENT, event.map(|event| OsString::from(event.name())))];
        variables.extend(VARIABLES.map(|name| (name, None)));
        // Git's paths are relative to the worktree, and tasks can run elsewhere.
        for name in ["GIT_DIR", "GIT_INDEX_FILE", "GIT_WORK_TREE"] {
            if let Some(path) = env::var_os(name) {
                variables.push((name, Some(absolute(&path))));
            }
        }
        // Git only sets the first one in a linked worktree. It would then take
        // the directory of a task for the root, and list files that do not exist.
        if env::var_os("GIT_DIR").is_some() && env::var_os("GIT_WORK_TREE").is_none() {
            variables.push(("GIT_WORK_TREE", Some(root.into())));
        }

        let mut set = |name, value: Option<OsString>| {
            variables.retain(|(other, _)| *other != name);
            variables.push((name, value));
        };
        let argument = |index: usize| args.get(index).cloned();
        // Without arguments a user started this, not Git: there may be nothing
        // on the standard input, and reading it would block.
        let save = |prefix| -> Result<Option<NamedTempFile>> {
            if args.is_empty() {
                return Ok(None);
            }
            save_input(prefix)
                .map(Some)
                .map_err(|reason| Error::HookInput { reason })
        };
        let mut input = None;
        match event {
            None | Some(Event::PreCommit | Event::PreMergeCommit | Event::PreApplypatch) => {}
            Some(Event::CommitMsg | Event::ApplypatchMsg) => {
                set(COMMIT_MSG_FILE, args.first().map(|path| absolute(path)));
            }
            Some(Event::PrepareCommitMsg) => {
                set(COMMIT_MSG_FILE, args.first().map(|path| absolute(path)));
                set(COMMIT_MSG_SOURCE, argument(1));
                set(COMMIT_MSG_OBJECT, argument(2));
            }
            Some(Event::PrePush) => {
                set(PUSH_REMOTE, argument(0));
                set(PUSH_URL, argument(1));
                input = save("mh-push-refs-")?;
                set(
                    PUSH_REFS_FILE,
                    input.as_ref().map(|file| file.path().into()),
                );
            }
            Some(Event::PreRebase) => {
                set(REBASE_UPSTREAM, argument(0));
                set(REBASE_BRANCH, argument(1));
            }
            Some(Event::PostCheckout) => {
                set(CHECKOUT_PREVIOUS_HEAD, argument(0));
                set(CHECKOUT_NEW_HEAD, argument(1));
                set(CHECKOUT_IS_BRANCH, argument(2));
            }
            Some(Event::PostMerge) => set(MERGE_IS_SQUASH, argument(0)),
            Some(Event::PostRewrite) => {
                set(REWRITE_COMMAND, argument(0));
                input = save("mh-rewrite-commits-")?;
                set(
                    REWRITE_COMMITS_FILE,
                    input.as_ref().map(|file| file.path().into()),
                );
            }
        }
        Ok(Self {
            variables,
            _input: input,
        })
    }
}

fn absolute(path: &OsStr) -> OsString {
    std::path::absolute(path).map_or_else(|_| path.to_owned(), PathBuf::into_os_string)
}

/// Copy what Git writes on the standard input to a file.
fn save_input(prefix: &str) -> io::Result<NamedTempFile> {
    let mut file = tempfile::Builder::new().prefix(prefix).tempfile()?;
    io::copy(&mut io::stdin().lock(), &mut file)?;
    file.flush()?;
    Ok(file)
}

/// The files of the run, relative to the worktree.
struct Files {
    /// The files that start the tasks: the staged ones, or all with `--all`.
    candidates: Vec<StagedFile>,
    /// Only read when a task asks for them.
    tracked: Vec<PathBuf>,
}

impl Files {
    fn read(options: &Run, tasks: &[(&HookTask, FilePolicy)]) -> Result<Self> {
        let needs_all = tasks.iter().any(|(_, policy)| *policy == FilePolicy::All);
        let tracked = if options.all || needs_all {
            git::tracked_files()?
        } else {
            Vec::new()
        };
        let candidates = if options.all {
            tracked
                .iter()
                .map(|path| StagedFile {
                    path: path.clone(),
                    deleted: false,
                })
                .collect()
        } else if has_filters(options.event) {
            git::staged_files()?
        } else {
            Vec::new()
        };
        Ok(Self {
            candidates,
            tracked,
        })
    }
}

/// The files that a task is about.
struct Filter<'a> {
    location: Location,
    sources: Sources,
    types: &'a FileTypes,
}

impl<'a> Filter<'a> {
    fn new(task: &'a HookTask, root: &Path) -> Result<Self> {
        let location = Location::new(root, &task.dir);
        Ok(Self {
            sources: Sources::new(task, &location)?,
            location,
            types: task.types(),
        })
    }

    /// The same file has to satisfy both: a source of another type must not
    /// start the task on behalf of a file that is not a source.
    fn concerns(&self, path: &Path) -> bool {
        self.sources.contains(path) && self.types.contains(path)
    }

    fn is_empty(&self) -> bool {
        !self.sources.is_declared() && self.types.is_empty()
    }
}

/// The arguments of `task`, or `None` to skip it.
fn arguments(
    event: Option<Event>,
    task: &HookTask,
    policy: FilePolicy,
    files: &Files,
    filter: &Filter,
    root: &Path,
) -> Result<Option<Vec<String>>> {
    // A task with neither files nor filters has nothing to be compared with.
    let unconditional = policy == FilePolicy::None && filter.is_empty();
    if has_filters(event)
        && !unconditional
        // Deletions count: a remaining file may depend on the deleted one.
        && !files
            .candidates
            .iter()
            .any(|file| filter.concerns(&file.path))
    {
        return Ok(None);
    }

    let selected: Vec<&Path> = match policy {
        FilePolicy::None => return Ok(Some(Vec::new())),
        FilePolicy::Staged => files
            .candidates
            .iter()
            .filter(|file| !file.deleted)
            .map(|file| file.path.as_path())
            .filter(|path| filter.concerns(path) && is_file(path))
            .collect(),
        FilePolicy::All => files
            .tracked
            .iter()
            .map(PathBuf::as_path)
            .filter(|path| filter.concerns(path) && is_file(path))
            .collect(),
    };
    // Many tools check the whole project when they receive no file.
    if selected.is_empty() {
        return Ok(None);
    }

    selected
        .into_iter()
        .map(|path| {
            let argument = filter
                .location
                .relative(path)
                .unwrap_or_else(|| root.join(path));
            argument
                .to_str()
                .map(protect)
                // Mise replaces such a name with another one, so the task would
                // check a file that does not exist.
                .ok_or_else(|| Error::PathNotUtf8 {
                    task: task.name.clone(),
                    path: path.display().to_string(),
                })
        })
        .collect::<Result<_>>()
        .map(Some)
}

/// Whether `path` is still on disk. Symbolic links count, even broken ones.
fn is_file(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|data| !data.is_dir())
}

/// Keep a path from being read as an option, or as the separator of Mise.
fn protect(path: &str) -> String {
    let path = if cfg!(windows) {
        path.replace('\\', "/")
    } else {
        path.to_owned()
    };
    if path.starts_with('-') || path == mise::SEPARATOR {
        format!("./{path}")
    } else {
        path
    }
}

/// The content of the candidates on disk, to find the ones tasks modify.
struct Snapshot(Vec<Option<u64>>);

impl Snapshot {
    fn take(files: &[StagedFile]) -> Self {
        Self(files.iter().map(|file| digest(&file.path)).collect())
    }

    /// The files that changed since.
    fn changed(&self, files: &[StagedFile]) -> Vec<PathBuf> {
        files
            .iter()
            .zip(&self.0)
            .filter(|(file, before)| digest(&file.path) != **before)
            .map(|(file, _)| file.path.clone())
            .collect()
    }

    /// The files that changed since, and that Git would commit without the
    /// change. A task can stage its own changes, which leaves none.
    fn modified(&self, files: &[StagedFile]) -> Result<Vec<PathBuf>> {
        let changed = self.changed(files);
        if changed.is_empty() {
            return Ok(changed);
        }
        let unstaged = git::unstaged_files()?;
        Ok(changed
            .into_iter()
            .filter(|path| unstaged.contains(path))
            .collect())
    }
}

fn digest(path: &Path) -> Option<u64> {
    let mut hasher = DefaultHasher::new();
    fs::read(path).ok()?.hash(&mut hasher);
    Some(hasher.finish())
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::ordinary("src/a b.py", "src/a b.py")]
    #[case::option("-rf", "./-rf")]
    #[case::separator(":::", "./:::")]
    #[case::dash_in_a_directory("a/-b", "a/-b")]
    fn a_path_is_never_read_as_an_option(#[case] path: &str, #[case] expected: &str) {
        assert_eq!(protect(path), expected);
    }
}
