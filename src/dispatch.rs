//! `mh run`: from a Git event to the tasks that Mise runs.

use std::env;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use tempfile::NamedTempFile;

use crate::discovery::{self, HookTask};
use crate::error::{Error, Result};
use crate::filter;
use crate::git::{self, StagedFile};
use crate::mise::{self, Invocation};
use crate::recheck::Recheck;
use crate::sources::{Location, Sources};
use crate::tags::{Event, FilePolicy};

/// What tasks read about the event. Not `MISE_`: Mise reads those as settings.
const EVENT: &str = "MH_EVENT";
const COMMIT_MSG_FILE: &str = "MH_COMMIT_MSG_FILE";
const PUSH_REMOTE: &str = "MH_PUSH_REMOTE";
const PUSH_URL: &str = "MH_PUSH_URL";
const PUSH_REFS_FILE: &str = "MH_PUSH_REFS_FILE";

/// Whether a hook started this process, through one of its tasks.
pub(crate) fn in_a_hook() -> bool {
    env::var_os(EVENT).is_some()
}

/// Run the tasks of `event`, and return the exit code of Mise.
pub(crate) fn run(event: Event, args: &[OsString]) -> Result<ExitCode> {
    // First, so that a user can still commit when Mise or its configuration is
    // what does not work.
    if !filter::allows(event)? {
        return Ok(ExitCode::SUCCESS);
    }

    let root = git::worktree()?;
    let context = Context::new(event, args, &root)?;
    // Everything below is relative to the worktree. Git already starts hooks
    // there, but a user can run this command from any directory.
    env::set_current_dir(&root).map_err(|reason| Error::Directory {
        path: root.display().to_string(),
        reason,
    })?;

    let tasks = discovery::hook_tasks(mise::tasks()?)?;
    let tasks = discovery::for_event(&tasks, event);
    // The usual case for most events: do not ask Git for anything.
    if tasks.is_empty() {
        return Ok(ExitCode::SUCCESS);
    }

    let files = Files::read(event, &tasks)?;
    let mut invocations = Vec::new();
    for (task, policy) in tasks {
        if let Some(args) = arguments(event, task, policy, &files, &root)? {
            invocations.push(Invocation {
                task: &task.name,
                args,
            });
        }
    }
    if invocations.is_empty() {
        return Ok(ExitCode::SUCCESS);
    }

    let before = Snapshot::take(&files.staged);
    let staged: Vec<_> = files.staged.iter().map(|file| file.path.clone()).collect();
    let recheck = Recheck::start(&staged)?;
    // The message is not among the sources, so Mise would consider a task up to
    // date when only the message changed.
    let force = event == Event::CommitMsg || recheck.needed;
    let code = mise::run(&invocations, force, &context.variables)?;

    // Reported even when a task failed: a formatter often does both.
    let modified = before.modified(&files.staged)?;
    recheck.finish(&modified)?;
    if !modified.is_empty() {
        return Err(Error::StagedFilesModified {
            files: modified
                .iter()
                .map(|path| format!("  {}", path.display()))
                .collect::<Vec<_>>()
                .join("\n"),
        });
    }
    Ok(code)
}

/// What Git says about the event, as environment variables.
///
/// Variables rather than arguments, which are for files, and rather than the
/// standard input, which Mise does not connect to tasks that run in parallel.
struct Context {
    variables: Vec<(&'static str, Option<OsString>)>,
    /// Deleted when dropped, so it has to outlive the tasks.
    _refs: Option<NamedTempFile>,
}

impl Context {
    fn new(event: Event, args: &[OsString], root: &Path) -> Result<Self> {
        let mut variables = vec![
            (EVENT, Some(OsString::from(event.name()))),
            // `None` removes the variable: a hook can start another one.
            (COMMIT_MSG_FILE, None),
            (PUSH_REMOTE, None),
            (PUSH_URL, None),
            (PUSH_REFS_FILE, None),
        ];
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
        let mut refs = None;
        match event {
            Event::PreCommit => {}
            Event::CommitMsg => set(COMMIT_MSG_FILE, args.first().map(|path| absolute(path))),
            Event::PrePush => {
                set(PUSH_REMOTE, args.first().cloned());
                set(PUSH_URL, args.get(1).cloned());
                // Without arguments a user started this, not Git: there may be
                // nothing on the standard input, and reading it would block.
                if !args.is_empty() {
                    let file = save_refs().map_err(|reason| Error::PushRefs { reason })?;
                    set(PUSH_REFS_FILE, Some(file.path().into()));
                    refs = Some(file);
                }
            }
        }
        Ok(Self {
            variables,
            _refs: refs,
        })
    }
}

fn absolute(path: &OsStr) -> OsString {
    std::path::absolute(path).map_or_else(|_| path.to_owned(), PathBuf::into_os_string)
}

/// Copy the refs to push from the standard input to a file.
fn save_refs() -> io::Result<NamedTempFile> {
    let mut file = tempfile::Builder::new()
        .prefix("mh-push-refs-")
        .tempfile()?;
    io::copy(&mut io::stdin().lock(), &mut file)?;
    file.flush()?;
    Ok(file)
}

/// The files of the event, relative to the worktree.
struct Files {
    staged: Vec<StagedFile>,
    /// Only read when a task asks for them.
    tracked: Vec<PathBuf>,
}

impl Files {
    fn read(event: Event, tasks: &[(&HookTask, FilePolicy)]) -> Result<Self> {
        let needs_all = tasks.iter().any(|(_, policy)| *policy == FilePolicy::All);
        Ok(Self {
            staged: match event {
                Event::PreCommit => git::staged_files()?,
                Event::CommitMsg | Event::PrePush => Vec::new(),
            },
            tracked: if needs_all {
                git::tracked_files()?
            } else {
                Vec::new()
            },
        })
    }
}

/// The arguments of `task`, or `None` to skip it.
fn arguments(
    event: Event,
    task: &HookTask,
    policy: FilePolicy,
    files: &Files,
    root: &Path,
) -> Result<Option<Vec<String>>> {
    let location = Location::new(root, &task.dir);
    let sources = Sources::new(task, &location)?;
    let types = task.types();
    // The same file has to satisfy both: a source of another type must not
    // start the task on behalf of a file that is not a source.
    let concerns = |path: &Path| sources.contains(path) && types.contains(path);

    // Only `pre-commit` has a list of changes to compare with the filters.
    // A task with neither files nor filters has nothing to be compared with.
    let unconditional = policy == FilePolicy::None && !sources.is_declared() && types.is_empty();
    if event == Event::PreCommit
        && !unconditional
        // Deletions count: a remaining file may depend on the deleted one.
        && !files.staged.iter().any(|file| concerns(&file.path))
    {
        return Ok(None);
    }

    let selected: Vec<&Path> = match policy {
        FilePolicy::None => return Ok(Some(Vec::new())),
        FilePolicy::Staged => files
            .staged
            .iter()
            .filter(|file| !file.deleted)
            .map(|file| file.path.as_path())
            .filter(|path| concerns(path) && is_file(path))
            .collect(),
        FilePolicy::All => files
            .tracked
            .iter()
            .map(PathBuf::as_path)
            .filter(|path| concerns(path) && is_file(path))
            .collect(),
    };
    // Many tools check the whole project when they receive no file.
    if selected.is_empty() {
        return Ok(None);
    }

    selected
        .into_iter()
        .map(|path| {
            let argument = location.relative(path).unwrap_or_else(|| root.join(path));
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

/// The content of the staged files on disk, to find the ones tasks modify.
struct Snapshot(Vec<Option<u64>>);

impl Snapshot {
    fn take(files: &[StagedFile]) -> Self {
        Self(files.iter().map(|file| digest(&file.path)).collect())
    }

    /// The files that changed since, and that Git would commit without the
    /// change. A task can stage its own changes, which leaves none.
    fn modified(&self, files: &[StagedFile]) -> Result<Vec<PathBuf>> {
        let changed: Vec<_> = files
            .iter()
            .zip(&self.0)
            .filter(|(file, before)| digest(&file.path) != **before)
            .map(|(file, _)| file.path.clone())
            .collect();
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
