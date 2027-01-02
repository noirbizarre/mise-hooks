//! The only place that talks to Git.

use std::env;
use std::ffi::OsStr;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use crate::error::{Error, Result};
use crate::tags::Event;

/// The first Git release that runs hooks declared in its configuration.
///
/// Older releases ignore them without a word, so installing there would look
/// like it worked.
const MINIMUM_VERSION: (u32, u32) = (2, 54);

/// Which configuration file holds the hooks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scope {
    /// The current worktree only.
    Worktree,
    /// The repository, with all its worktrees.
    Repository,
}

impl Scope {
    const fn flag(self) -> &'static str {
        match self {
            Self::Worktree => "--worktree",
            Self::Repository => "--local",
        }
    }
}

/// Fail unless Git runs hooks declared in its configuration.
pub(crate) fn require_config_hooks() -> Result<()> {
    let output = succeed(&["--version"])?;
    let found = output.trim().trim_start_matches("git version ");
    // A version that cannot be read is not proof of an old Git.
    match parse_version(found) {
        Some(version) if version < MINIMUM_VERSION => Err(Error::GitOutdated {
            found: found.to_owned(),
            required: format!("{}.{}", MINIMUM_VERSION.0, MINIMUM_VERSION.1),
        }),
        _ => Ok(()),
    }
}

/// Vendors add their own suffix, such as `2.50.1 (Apple Git-155)` or
/// `2.54.0.windows.1`, so only the first two numbers are read.
fn parse_version(version: &str) -> Option<(u32, u32)> {
    let mut parts = version.split('.');
    Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
}

/// Whether the current directory is in a worktree. Fails outside of a
/// repository.
pub(crate) fn in_worktree() -> Result<bool> {
    Ok(succeed(&["rev-parse", "--is-inside-work-tree"])?.trim() == "true")
}

/// The narrowest scope available here.
pub(crate) fn default_scope() -> Result<Scope> {
    // Also what fails outside of a repository. From the root of a bare
    // repository there is no worktree to target: its own `config.worktree`
    // does not apply to the linked ones.
    let in_worktree = in_worktree()?;
    // Without the extension, Git has a single file for all the worktrees.
    let separate = config(&[
        "--type=bool",
        "--default=false",
        "--get",
        "extensions.worktreeConfig",
    ])?
    .trim()
        == "true";

    Ok(if in_worktree && separate {
        Scope::Worktree
    } else {
        Scope::Repository
    })
}

/// The entries of `[hook "<name>"]`, as (key, value), without the section name.
pub(crate) fn hook_entries(scope: Scope, name: &str) -> Result<Vec<(String, String)>> {
    let prefix = format!("hook.{name}.");
    // The names come from `Event`, so nothing in them needs escaping but dots.
    let pattern = format!("^hook\\.{name}\\.");
    let output = config(&[scope.flag(), "--null", "--get-regexp", &pattern])?;

    Ok(output
        .split_terminator('\0')
        .map(|entry| {
            let (key, value) = entry.split_once('\n').unwrap_or((entry, ""));
            let key = key.strip_prefix(&prefix).unwrap_or(key);
            (key.to_owned(), value.to_owned())
        })
        .collect())
}

/// Set one entry of `[hook "<name>"]`, replacing all its values.
pub(crate) fn set_hook_entry(scope: Scope, name: &str, key: &str, value: &str) -> Result<()> {
    let key = format!("hook.{name}.{key}");
    succeed(&["config", scope.flag(), "--replace-all", &key, value]).map(drop)
}

/// Remove one entry of `[hook "<name>"]`, which has to exist.
pub(crate) fn unset_hook_entry(scope: Scope, name: &str, key: &str) -> Result<()> {
    let key = format!("hook.{name}.{key}");
    succeed(&["config", scope.flag(), "--unset-all", &key]).map(drop)
}

/// Whether some configuration file gives `[hook "<name>"]` a command.
pub(crate) fn has_hook_command(name: &str) -> Result<bool> {
    let key = format!("hook.{name}.command");
    Ok(!config(&["--get", &key])?.is_empty())
}

/// Remove `[hook "<name>"]`, which has to exist.
pub(crate) fn remove_hook(scope: Scope, name: &str) -> Result<()> {
    let section = format!("hook.{name}");
    succeed(&["config", scope.flag(), "--remove-section", &section]).map(drop)
}

/// Every active hook Git runs on `event`, in the words of Git.
pub(crate) fn hooks(event: Event) -> Result<Vec<String>> {
    let output = run(&["hook", "list", "-z", event.name()])?;
    // Exits with 1 when there is none.
    if output.status.code() == Some(1) {
        return Ok(Vec::new());
    }
    let output = check(&["hook", "list"], &output)?;
    Ok(output
        .split_terminator('\0')
        // Git lists disabled hooks too, marked this way.
        .filter(|hook| !hook.starts_with("disabled\t"))
        .map(ToOwned::to_owned)
        .collect())
}

/// The root of the current worktree.
pub(crate) fn worktree() -> Result<PathBuf> {
    let output = succeed(&["rev-parse", "--show-toplevel"])?;
    Ok(PathBuf::from(output.trim_end_matches(['\r', '\n'])))
}

/// A file that the commit adds, changes or deletes.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct StagedFile {
    pub(crate) path: PathBuf,
    pub(crate) deleted: bool,
}

/// The mode of a submodule, which is a commit and not a file.
const SUBMODULE: &str = "160000";

/// The files that differ between the last commit and the index.
pub(crate) fn staged_files() -> Result<Vec<StagedFile>> {
    let output = bytes(&[
        "diff",
        "--cached",
        "--raw",
        "-z",
        // A rename is a deletion and an addition.
        "--no-renames",
        // Not left to the user's configuration.
        "--no-relative",
        "--no-ext-diff",
    ])?;
    Ok(parse_raw_diff(&output))
}

/// Parse `:<old mode> <new mode> <old id> <new id> <status>`, then the path.
fn parse_raw_diff(output: &[u8]) -> Vec<StagedFile> {
    let mut fields = output.split(|byte| *byte == 0);
    let mut files = Vec::new();
    while let (Some(change), Some(path)) = (fields.next(), fields.next()) {
        let change = String::from_utf8_lossy(change);
        let mut change = change.trim_start_matches(':').split(' ');
        let (old_mode, new_mode) = (change.next(), change.next());
        if [old_mode, new_mode].contains(&Some(SUBMODULE)) {
            continue;
        }
        files.push(StagedFile {
            path: path_from(path),
            deleted: change.next_back() == Some("D"),
        });
    }
    files
}

/// The submodules that the commit adds, relative to the worktree.
pub(crate) fn new_submodules() -> Result<Vec<PathBuf>> {
    let output = bytes(&[
        "diff",
        "--cached",
        "--raw",
        "-z",
        "--no-renames",
        "--no-relative",
        "--no-ext-diff",
        // The configuration and `.gitmodules` can hide submodules.
        "--ignore-submodules=none",
    ])?;
    Ok(parse_new_submodules(&output))
}

/// Same format as [`parse_raw_diff`]. A file replaced by a submodule counts.
fn parse_new_submodules(output: &[u8]) -> Vec<PathBuf> {
    let mut fields = output.split(|byte| *byte == 0);
    let mut submodules = Vec::new();
    while let (Some(change), Some(path)) = (fields.next(), fields.next()) {
        let change = String::from_utf8_lossy(change);
        let mut modes = change.trim_start_matches(':').split(' ');
        let (old_mode, new_mode) = (modes.next(), modes.next());
        if new_mode == Some(SUBMODULE) && old_mode != Some(SUBMODULE) {
            submodules.push(path_from(path));
        }
    }
    submodules
}

/// The current branch, or `None` when `HEAD` is detached.
pub(crate) fn branch() -> Result<Option<String>> {
    // Not `--short`, which writes `heads/main` when a tag is also named `main`.
    let args = ["symbolic-ref", "--quiet", "HEAD"];
    let output = run(&args)?;
    if output.status.code() == Some(1) {
        return Ok(None);
    }
    let name = check(&args, &output)?;
    let name = name.trim_end_matches(['\r', '\n']);
    Ok(Some(
        name.strip_prefix("refs/heads/").unwrap_or(name).to_owned(),
    ))
}

/// A file in the index.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct IndexedFile {
    /// Relative to the current directory.
    pub(crate) path: PathBuf,
    /// In bytes, as Git stores it.
    pub(crate) size: u64,
}

/// The files of the index among `paths`, without submodules. Without `paths`,
/// all the ones of the current directory.
pub(crate) fn indexed_files(paths: &[PathBuf]) -> Result<Vec<IndexedFile>> {
    let output = Command::new("git")
        .args([
            // A name such as `[a].py` is not a pattern.
            "--literal-pathspecs",
            "ls-files",
            "-z",
            "--format=%(objectmode) %(objectsize) %(path)",
            // Otherwise, a misspelled path would be a check that finds nothing.
            "--error-unmatch",
            "--",
        ])
        .args(paths)
        .env("LC_ALL", "C")
        .output()
        .map_err(not_started)?;
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr);
        if let Some(path) = unmatched(&message) {
            return Err(Error::NotTracked {
                path: path.to_owned(),
            });
        }
    }
    check(&["ls-files"], &output)?;

    let mut files = parse_index(&output.stdout);
    // A file in conflict has one entry per version.
    files.dedup_by(|a, b| a.path == b.path);
    Ok(files)
}

/// The path in `error: pathspec '<path>' did not match any file(s) known to git`.
fn unmatched(message: &str) -> Option<&str> {
    let (_, rest) = message.split_once("pathspec '")?;
    let (path, _) = rest.split_once("' did not match")?;
    Some(path)
}

/// Parse `<mode> <size> <path>`. A submodule has no size.
fn parse_index(output: &[u8]) -> Vec<IndexedFile> {
    output
        .split(|byte| *byte == 0)
        .filter_map(|entry| {
            let mut fields = entry.splitn(3, |byte| *byte == b' ');
            let mode = fields.next()?;
            let size = String::from_utf8_lossy(fields.next()?);
            let path = path_from(fields.next()?);
            (mode != SUBMODULE.as_bytes()).then_some(())?;
            Some(IndexedFile {
                path,
                size: size.parse().ok()?,
            })
        })
        .collect()
}

/// The files in the index, without submodules.
pub(crate) fn tracked_files() -> Result<Vec<PathBuf>> {
    let output = bytes(&["ls-files", "--stage", "-z"])?;
    let mut files: Vec<_> = output
        .split(|byte| *byte == 0)
        // `<mode> <id> <stage>`, a tab, then the path.
        .filter_map(|entry| {
            let tab = entry.iter().position(|byte| *byte == b'\t')?;
            let is_submodule = entry.starts_with(SUBMODULE.as_bytes());
            (!is_submodule).then(|| path_from(&entry[tab + 1..]))
        })
        .collect();
    // A file in conflict has one entry per version.
    files.dedup();
    Ok(files)
}

/// The files that differ between the index and the disk.
pub(crate) fn unstaged_files() -> Result<Vec<PathBuf>> {
    let output = bytes(&[
        "diff",
        "--name-only",
        "-z",
        "--no-renames",
        "--no-relative",
        "--no-ext-diff",
    ])?;
    Ok(paths(&output).collect())
}

/// Whether Git commits the paths of its command line, as `git commit <path>`.
///
/// It then reads a temporary index, and has already prepared the one of the user
/// for after the commit. A change to the first would be missing from the second,
/// which would stage the version from before the change.
pub(crate) fn commits_paths() -> bool {
    env::var_os("GIT_INDEX_FILE").is_some_and(|index| is_temporary_index(Path::new(&index)))
}

/// Git has no other sign of it than the name, `next-index-<pid>.lock`.
fn is_temporary_index(index: &Path) -> bool {
    index
        .file_name()
        .is_some_and(|name| name.to_string_lossy().starts_with("next-index-"))
}

/// Replace the version of `files` in the index with the one on disk.
///
/// `files` are relative to the worktree, which is the current directory.
pub(crate) fn stage(files: &[PathBuf]) -> Result<()> {
    // On the standard input, a name is never a pattern or an option, and the
    // system does not limit the length of the list.
    let args = ["update-index", "-z", "--stdin"];
    let mut list = Vec::new();
    for path in files {
        list.extend_from_slice(path.as_os_str().as_encoded_bytes());
        list.push(0);
    }

    let mut child = Command::new("git")
        .args(args)
        .env("LC_ALL", "C")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(not_started)?;
    // Taken, so that it is closed: Git waits for the end of the list.
    let written = child
        .stdin
        .take()
        .map_or(Ok(()), |mut input| input.write_all(&list));
    let output = child.wait_with_output().map_err(not_started)?;
    // First, because Git says why it stopped reading.
    check(&args, &output)?;
    written.map_err(not_started)
}

/// The path of a file of mise-hooks in the Git directory of this worktree.
pub(crate) fn private_path(name: &str) -> Result<PathBuf> {
    let output = succeed(&["rev-parse", "--git-path", name])?;
    Ok(PathBuf::from(output.trim_end_matches(['\r', '\n'])))
}

/// Read a list of paths that each end with a NUL.
pub(crate) fn paths(list: &[u8]) -> impl Iterator<Item = PathBuf> {
    list.split(|byte| *byte == 0)
        .filter(|path| !path.is_empty())
        .map(path_from)
}

/// A path as Git writes it with `-z`: without quotes, in the bytes of the disk.
#[cfg(unix)]
fn path_from(bytes: &[u8]) -> PathBuf {
    use std::os::unix::ffi::OsStrExt;
    PathBuf::from(OsStr::from_bytes(bytes))
}

/// A path as Git writes it with `-z`: without quotes, and always in UTF-8.
#[cfg(not(unix))]
fn path_from(bytes: &[u8]) -> PathBuf {
    PathBuf::from(OsStr::new(String::from_utf8_lossy(bytes).as_ref()))
}

/// Read the configuration. An absent key is an empty result, not an error.
fn config(args: &[&str]) -> Result<String> {
    let args = [&["config"], args].concat();
    let output = run(&args)?;
    if output.status.code() == Some(1) {
        return Ok(String::new());
    }
    check(&args, &output)
}

fn succeed(args: &[&str]) -> Result<String> {
    check(args, &run(args)?)
}

/// Like [`succeed`], for output that holds paths, which may not be UTF-8.
fn bytes(args: &[&str]) -> Result<Vec<u8>> {
    let output = run(args)?;
    check(args, &output)?;
    Ok(output.stdout)
}

fn run(args: &[&str]) -> Result<Output> {
    Command::new("git")
        .args(args)
        // Messages are compared below, and Git translates them.
        .env("LC_ALL", "C")
        .output()
        .map_err(not_started)
}

fn not_started(reason: io::Error) -> Error {
    match reason.kind() {
        io::ErrorKind::NotFound => Error::GitNotFound,
        _ => Error::GitNotStarted { reason },
    }
}

fn check(args: &[&str], output: &Output) -> Result<String> {
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    let message = String::from_utf8_lossy(&output.stderr);
    if message.contains("not a git repository") {
        return Err(Error::NotARepository);
    }
    Err(Error::GitFailed {
        command: format!("git {}", args.join(" ")),
        message: message.trim().to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::plain("2.54.0", Some((2, 54)))]
    #[case::apple("2.50.1 (Apple Git-155)", Some((2, 50)))]
    #[case::windows("2.56.1.windows.2", Some((2, 56)))]
    #[case::two_numbers("3.0", Some((3, 0)))]
    #[case::unreadable("next", None)]
    fn the_version_is_read_whatever_the_vendor_adds(
        #[case] version: &str,
        #[case] expected: Option<(u32, u32)>,
    ) {
        assert_eq!(parse_version(version), expected);
    }

    #[rstest]
    #[case::commit(".git/index", false)]
    #[case::commit_all("/repo/.git/index.lock", false)]
    #[case::commit_path("/repo/.git/next-index-4242.lock", true)]
    fn the_index_of_a_commit_of_paths_is_recognized(#[case] index: &str, #[case] expected: bool) {
        assert_eq!(is_temporary_index(Path::new(index)), expected);
    }

    #[test]
    fn only_added_submodules_are_new() {
        let output = b":000000 160000 0000000 1111111 A\0added\0\
            :100644 160000 1111111 2222222 T\0replaced\0\
            :160000 160000 1111111 2222222 M\0updated\0\
            :160000 000000 1111111 0000000 D\0removed\0\
            :000000 100644 0000000 1111111 A\0file\0";

        assert_eq!(
            parse_new_submodules(output),
            [PathBuf::from("added"), PathBuf::from("replaced")]
        );
    }

    #[test]
    fn a_path_of_the_index_keeps_its_spaces_and_submodules_are_left_out() {
        assert_eq!(
            parse_index(b"100644 12 a  b\x00160000 - module\0"),
            [IndexedFile {
                path: PathBuf::from("a  b"),
                size: 12,
            }]
        );
    }

    #[test]
    fn submodules_are_not_files_and_deletions_are_marked() {
        let output = b":000000 100644 0000000 1111111 A\0a b\nc\0\
            :100644 000000 1111111 0000000 D\0-gone\0\
            :000000 160000 0000000 1111111 A\0module\0";

        assert_eq!(
            parse_raw_diff(output),
            [
                StagedFile {
                    path: PathBuf::from("a b\nc"),
                    deleted: false,
                },
                StagedFile {
                    path: PathBuf::from("-gone"),
                    deleted: true,
                },
            ]
        );
    }
}
