//! `mh check`: the usual checks of a repository, as commands for Mise tasks.
//!
//! Each problem is a line of the standard output. The error only gives their
//! number and the correction.

use std::fs;
use std::path::Path;

use globset::GlobBuilder;
use ignore::gitignore::GitignoreBuilder;

use crate::cli::{Check, Content, Files};
use crate::content::{self, Checked};
use crate::dispatch;
use crate::error::{Error, Result};
use crate::git::{self, IndexedFile};
use crate::tags::Event;

/// Run one check, which fails when it finds a problem.
pub(crate) fn run(check: Check) -> Result<()> {
    match check {
        Check::EndOfFile { content } => correctable(&content, |_, text| content::end_of_file(text)),
        Check::TrailingWhitespace { content } => correctable(&content, |path, text| {
            content::trailing_whitespace(text, content::is_markdown(path))
        }),
        Check::LineEndings { ending, content } => {
            correctable(&content, |_, text| content::line_endings(text, ending))
        }
        Check::ByteOrderMarker { content } => {
            correctable(&content, |_, text| content::byte_order_marker(text))
        }
        Check::Conflicts { files } => conflicts(&files),
        Check::LargeFiles { max_size, files } => large_files(&files, max_size),
        Check::NewSubmodules => new_submodules(),
        Check::Branch { branches } => branch(&branches),
    }
}

/// The tracked files to check, relative to the current directory.
fn select(files: &Files) -> Result<Vec<IndexedFile>> {
    let invalid = |pattern: &str, reason| Error::InvalidExclude {
        pattern: pattern.to_owned(),
        reason,
    };
    // The empty root keeps the builder from stripping anything of the paths.
    let mut excluded = GitignoreBuilder::new("");
    for pattern in &files.exclude {
        excluded
            .add_line(None, pattern)
            .map_err(|reason| invalid(pattern, reason))?;
    }
    let excluded = excluded
        .build()
        .map_err(|reason| invalid(&files.exclude.join(", "), reason))?;

    let mut selected = git::indexed_files(&files.paths)?;
    selected.retain(|file| {
        // The parents too, so that `vendor/` excludes what it contains.
        !file
            .path
            .ancestors()
            .filter(|path| !path.as_os_str().is_empty())
            .any(|path| excluded.matched(path, path != file.path).is_ignore())
    });
    Ok(selected)
}

/// The content of a text file on disk, or `None` when there is none to check.
fn text(path: &Path) -> Result<Option<Vec<u8>>> {
    // Deleted without being staged, or a link, whose target is not the content.
    if !path.symlink_metadata().is_ok_and(|data| data.is_file()) {
        return Ok(None);
    }
    let content = fs::read(path).map_err(|reason| Error::Unreadable {
        path: path.display().to_string(),
        reason,
    })?;
    // How Git recognizes a binary file. It includes UTF-16, which has no byte
    // to compare with the ones of the checks.
    let binary = content.iter().take(8000).any(|byte| *byte == 0);
    Ok((!binary).then_some(content))
}

/// Run a check that knows the correct content of a file.
fn correctable(options: &Content, check: impl Fn(&Path, &[u8]) -> Checked) -> Result<()> {
    let mut count = 0;
    let mut corrected = 0;
    for file in select(&options.files)? {
        let Some(content) = text(&file.path)? else {
            continue;
        };
        let checked = check(&file.path, &content);
        if checked.problems.is_empty() {
            continue;
        }
        if options.fix {
            // Only the file on disk: the user reviews the change, then stages it.
            fs::write(&file.path, checked.corrected).map_err(|reason| Error::Unwritable {
                path: file.path.display().to_string(),
                reason,
            })?;
            corrected += 1;
        }
        for (line, problem) in &checked.problems {
            println!("{}:{line}: {problem}", file.path.display());
        }
        count += checked.problems.len();
    }
    match (count, corrected) {
        (0, _) => Ok(()),
        (count, 0) => Err(Error::Incorrect { count }),
        // A success would let Git commit or push the version without the change.
        (_, count) => Err(Error::Corrected { count }),
    }
}

fn conflicts(files: &Files) -> Result<()> {
    let mut count = 0;
    for file in select(files)? {
        let Some(content) = text(&file.path)? else {
            continue;
        };
        for (line, marker) in markers(&content) {
            println!("{}:{line}: conflict marker {marker}", file.path.display());
            count += 1;
        }
    }
    match count {
        0 => Ok(()),
        count => Err(Error::ConflictMarkers { count }),
    }
}

/// The conflict markers, with their line numbers.
fn markers(content: &[u8]) -> Vec<(usize, &'static str)> {
    let mut found = Vec::new();
    let mut in_conflict = false;
    for (index, line) in content.split(|byte| *byte == b'\n').enumerate() {
        let is = |marker: &str| {
            line.strip_prefix(marker.as_bytes())
                // A longer row of the same character is not a marker.
                .is_some_and(|rest| matches!(rest.first(), None | Some(b' ' | b'\r')))
        };
        let marker = if is("<<<<<<<") {
            in_conflict = true;
            "<<<<<<<"
        } else if is(">>>>>>>") {
            in_conflict = false;
            ">>>>>>>"
        // Alone, this one underlines a title in Markdown and reStructuredText.
        } else if in_conflict && is("=======") {
            "======="
        } else if in_conflict && is("|||||||") {
            "|||||||"
        } else {
            continue;
        };
        found.push((index + 1, marker));
    }
    found
}

fn large_files(files: &Files, limit: u64) -> Result<()> {
    let mut count = 0;
    for file in select(files)? {
        // Rounded up, so that a file just above the limit does not look equal.
        let size = file.size.div_ceil(1024);
        if size > limit {
            println!("{}: {size} KiB", file.path.display());
            count += 1;
        }
    }
    match count {
        0 => Ok(()),
        count => Err(Error::LargeFiles { count, limit }),
    }
}

fn new_submodules() -> Result<()> {
    let submodules = git::new_submodules()?;
    for path in &submodules {
        println!("{}: new submodule", path.display());
    }
    match submodules.len() {
        0 => Ok(()),
        count => Err(Error::NewSubmodules { count }),
    }
}

fn branch(protected: &[String]) -> Result<()> {
    let matchers = protected
        .iter()
        .map(|pattern| {
            GlobBuilder::new(pattern)
                // As in the branch rules of GitHub: `release/*` is one level.
                .literal_separator(true)
                .build()
                .map(|glob| glob.compile_matcher())
                .map_err(|reason| Error::InvalidBranch {
                    pattern: pattern.clone(),
                    reason,
                })
        })
        .collect::<Result<Vec<_>>>()?;

    let Some(event) = dispatch::current_event() else {
        // Said aloud, because a success would look like an accepted branch.
        eprintln!("The branch is not checked, because no Git hook is running.");
        return Ok(());
    };
    // No commit follows these events, and a task of `hook:always` would fail on
    // every checkout of a protected branch.
    if event == Event::PreRebase || event.is_after_the_operation() {
        eprintln!("The branch is not checked on {event}, which creates no commit.");
        return Ok(());
    }
    match git::branch()? {
        Some(branch) if matchers.iter().any(|glob| glob.is_match(&branch)) => {
            Err(Error::ProtectedBranch { branch })
        }
        // Without a branch, such as during a rebase, there is nothing to protect.
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::merge("a\n<<<<<<< HEAD\nb\n=======\nc\n>>>>>>> x\n", &[2, 4, 6])]
    #[case::with_the_ancestor("<<<<<<< a\n||||||| b\n=======\n>>>>>>> c", &[1, 2, 3, 4])]
    #[case::windows("<<<<<<< a\r\n=======\r\n>>>>>>> b\r\n", &[1, 2, 3])]
    #[case::partly_resolved("a\n>>>>>>> x\n", &[2])]
    #[case::title("Title\n=======\n", &[])]
    #[case::title_after_a_conflict("<<<<<<<\n>>>>>>>\n=======\n", &[1, 2])]
    #[case::longer("<<<<<<<<\n>>>>>>>>>\n", &[])]
    #[case::inside_a_line(" <<<<<<< a\n", &[])]
    fn only_conflict_markers_are_found(#[case] content: &str, #[case] expected: &[usize]) {
        let lines: Vec<_> = markers(content.as_bytes())
            .into_iter()
            .map(|(line, _)| line)
            .collect();
        assert_eq!(lines, expected);
    }
}
