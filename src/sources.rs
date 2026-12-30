//! Matches paths against a task's `sources`.
//!
//! Mise gives the patterns, not the files they select, so the matching is done
//! here with the same library and syntax: gitignore patterns where `!` excludes
//! and the last match wins.
//!
//! A pattern only selects what Mise itself considers when it decides whether a
//! task is up to date. Selecting more would be unsafe: Mise would not notice
//! that such a file changed, and would skip the task that has to check it.

use std::path::{Component, Path, PathBuf};

use ignore::Match;
use ignore::gitignore::{Gitignore, GitignoreBuilder};

use crate::error::{Error, Result};
use crate::mise::Task;

/// Mise's entry for "without the files Git ignores". Paths come from Git, which
/// never lists those.
const GITIGNORE_ENTRY: &str = "!@gitignore";

/// The compiled `sources` of one task, for paths relative to the worktree.
#[derive(Debug)]
pub(crate) struct Sources {
    /// `None` when the task declares no `sources`: everything matches.
    matcher: Option<Gitignore>,
}

impl Sources {
    /// Compile the `sources` of `task`, which runs in `location`.
    pub(crate) fn new(task: &Task, location: &Location) -> Result<Self> {
        if task.sources.is_empty() {
            return Ok(Self { matcher: None });
        }

        let invalid = |pattern: &str, reason: ignore::Error| Error::InvalidSource {
            task: task.name.clone(),
            pattern: pattern.to_owned(),
            reason,
        };
        // The empty root keeps the builder from stripping anything of the paths.
        let mut builder = GitignoreBuilder::new("");
        for pattern in &task.sources {
            if pattern == GITIGNORE_ENTRY {
                continue;
            }
            if let Some(line) = anchor(pattern, location) {
                builder
                    .add_line(None, &line)
                    .map_err(|reason| invalid(pattern, reason))?;
            }
        }
        let matcher = builder
            .build()
            .map_err(|reason| invalid(&task.sources.join(", "), reason))?;
        Ok(Self {
            matcher: Some(matcher),
        })
    }

    /// Whether the task declares `sources`.
    pub(crate) const fn is_declared(&self) -> bool {
        self.matcher.is_some()
    }

    /// Whether `path`, relative to the worktree, is one of the sources.
    pub(crate) fn contains(&self, path: &Path) -> bool {
        self.matcher.as_ref().is_none_or(|matcher| {
            // Inverted, as in Mise: what gitignore calls ignored is a source.
            matches!(matcher.matched(path, false), Match::Ignore(_))
        })
    }
}

/// Where a task runs, compared with the worktree.
#[derive(Debug)]
pub(crate) struct Location {
    /// The directory of the task relative to the worktree, or `None` outside.
    dir: Option<PathBuf>,
    /// The worktree, in each spelling an absolute pattern may use.
    roots: Vec<String>,
}

impl Location {
    pub(crate) fn new(root: &Path, dir: &Path) -> Self {
        // Mise and Git may spell the same directory differently, for example
        // `/tmp` and `/private/tmp` on macOS.
        let canonical = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        let relative = canonical(dir)
            .strip_prefix(canonical(root))
            .map(Path::to_path_buf)
            .ok();

        let mut roots = vec![slashes(root)];
        // Mise's own spelling of the worktree is `dir` without its relative end.
        if let Some(relative) = &relative
            && let Some(mise_root) = dir.ancestors().nth(relative.components().count())
        {
            roots.push(slashes(mise_root));
        }
        Self {
            dir: relative,
            roots,
        }
    }

    /// `path`, relative to the worktree, as the task has to write it.
    ///
    /// `None` when the task runs outside of the worktree.
    pub(crate) fn relative(&self, path: &Path) -> Option<PathBuf> {
        let dir: Vec<_> = self.dir.as_ref()?.components().collect();
        let path: Vec<_> = path.components().collect();
        let common = dir.iter().zip(&path).take_while(|(a, b)| a == b).count();
        Some(
            dir[common..]
                .iter()
                .map(|_| Component::ParentDir)
                .chain(path[common..].iter().copied())
                .collect(),
        )
    }
}

fn slashes(path: &Path) -> String {
    let path = path.to_string_lossy();
    if cfg!(windows) {
        path.replace('\\', "/")
    } else {
        path.into_owned()
    }
}

/// Rewrite one entry of `sources` as a gitignore line relative to the worktree.
///
/// `None` when it only selects files outside of the worktree.
fn anchor(pattern: &str, location: &Location) -> Option<String> {
    let (negation, body) = match pattern.strip_prefix('!') {
        Some(body) => ("!", body),
        None => ("", pattern),
    };
    // Backslashes are separators on Windows, for Mise too.
    let body = if cfg!(windows) && !body.starts_with("\\!") {
        body.replace('\\', "/")
    } else {
        body.to_owned()
    };

    // A template such as `{{config_root}}` gives an absolute pattern.
    if Path::new(&body).is_absolute() {
        let inside = location.roots.iter().find_map(|root| {
            body.strip_prefix(root.trim_end_matches('/'))?
                .strip_prefix('/')
        })?;
        return Some(format!("{negation}/{inside}"));
    }

    let mut parts: Vec<String> = location
        .dir
        .as_ref()?
        .components()
        .map(|part| escape(&part.as_os_str().to_string_lossy()))
        .collect();
    let body: Vec<&str> = body.split('/').filter(|part| *part != ".").collect();
    // An exclusion without a directory applies at any depth, as in gitignore.
    if !negation.is_empty() && body.len() == 1 {
        parts.push("**".to_owned());
    }
    for part in body {
        if part == ".." {
            parts.pop()?;
        } else {
            parts.push(part.to_owned());
        }
    }
    // The leading slash limits an inclusion to its directory. See the module's
    // documentation: Mise does not look deeper either.
    Some(format!("{negation}/{}", parts.join("/")))
}

/// Escape a directory name, so that it is not read as a pattern.
fn escape(name: &str) -> String {
    let mut escaped = String::with_capacity(name.len());
    for character in name.chars() {
        if "*?[]{}\\".contains(character) {
            escaped.push('\\');
        }
        escaped.push(character);
    }
    escaped
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;
    use rstest::rstest;

    use super::*;

    fn location(dir: &str) -> Location {
        Location {
            dir: Some(PathBuf::from(dir)),
            roots: vec!["/repo".to_owned()],
        }
    }

    fn matches(dir: &str, sources: &[&str], path: &str) -> bool {
        let task = Task {
            name: "lint".to_owned(),
            tags: Vec::new(),
            sources: sources.iter().map(ToString::to_string).collect(),
            dir: PathBuf::new(),
        };
        Sources::new(&task, &location(dir))
            .unwrap()
            .contains(Path::new(path))
    }

    #[rstest]
    #[case::no_sources(&[], "any/file", true)]
    #[case::recursive(&["src/**/*.py"], "src/a/b.py", true)]
    #[case::recursive_direct_child(&["src/**/*.py"], "src/b.py", true)]
    #[case::other_extension(&["src/**/*.py"], "src/b.rs", false)]
    #[case::everything_below(&["src/**"], "src/a/b", true)]
    #[case::hidden(&["**/*.yml"], ".github/ci.yml", true)]
    #[case::braces(&["{src,tests}/*.{py,pyi}"], "tests/a.pyi", true)]
    #[case::current_directory(&["./a.py"], "a.py", true)]
    #[case::excluded(&["src/**", "!src/gen/**"], "src/gen/a", false)]
    #[case::excluded_by_name(&["src/**", "!*.log"], "src/a/b.log", false)]
    #[case::last_match_wins(&["src/**", "!src/gen/**", "src/gen/keep"], "src/gen/keep", true)]
    #[case::only_exclusions(&["!src/**"], "a", false)]
    #[case::gitignore_entry(&["src/**", "!@gitignore"], "src/a", true)]
    #[case::escaped_negation(&["\\!a"], "!a", true)]
    // Neither of these is what Mise checks for freshness.
    #[case::not_deeper(&["*.py"], "src/a.py", false)]
    #[case::directory_alone(&["src"], "src/a.py", false)]
    fn paths_are_matched_as_mise_does(
        #[case] sources: &[&str],
        #[case] path: &str,
        #[case] expected: bool,
    ) {
        assert_eq!(matches("", sources, path), expected);
    }

    #[rstest]
    #[case::inside("sub", "*.txt", "sub/a.txt", true)]
    #[case::outside("sub", "*.txt", "a.txt", false)]
    #[case::parent("sub", "../other/*.txt", "other/a.txt", true)]
    #[case::above_the_worktree("sub", "../../*.txt", "a.txt", false)]
    #[case::special_name("a[b]", "*.txt", "a[b]/c.txt", true)]
    fn patterns_start_from_the_directory_of_the_task(
        #[case] dir: &str,
        #[case] source: &str,
        #[case] path: &str,
        #[case] expected: bool,
    ) {
        assert_eq!(matches(dir, &[source], path), expected);
    }

    // `/repo` is not absolute on Windows.
    #[cfg(unix)]
    #[rstest]
    #[case::inside("/repo/docs/*.md", true)]
    #[case::outside("/other/docs/*.md", false)]
    #[case::similar_name("/repository/docs/*.md", false)]
    fn absolute_patterns_are_supported(#[case] source: &str, #[case] expected: bool) {
        assert_eq!(matches("sub", &[source], "docs/a.md"), expected);
    }

    #[test]
    fn an_invalid_pattern_names_its_task() {
        let task = Task {
            name: "lint".to_owned(),
            tags: Vec::new(),
            sources: vec!["src/{a".to_owned()],
            dir: PathBuf::new(),
        };

        let error = Sources::new(&task, &location("")).unwrap_err();

        assert!(
            matches!(&error, Error::InvalidSource { task, .. } if task == "lint"),
            "{error}"
        );
    }

    #[rstest]
    #[case::root("", "src/a", "src/a")]
    #[case::same("src", "src/a", "a")]
    #[case::sibling("sub/deep", "src/a", "../../src/a")]
    #[case::similar_name("sub", "submarine/a", "../submarine/a")]
    fn paths_are_relative_to_the_directory_of_the_task(
        #[case] dir: &str,
        #[case] path: &str,
        #[case] expected: &str,
    ) {
        assert_eq!(
            location(dir).relative(Path::new(path)),
            Some(PathBuf::from(expected))
        );
    }
}
