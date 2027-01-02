//! `hook:types:*`, on real Git repositories and with a real Mise.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::Sandbox;
use pretty_assertions::assert_eq;
use rstest::rstest;

/// A repository with one task, which has these `sources` and tags, and with
/// these files committed.
///
/// The task prints its arguments, after a mark that Mise does not print itself.
fn repository(sources: &str, tags: &str, files: &[&str]) -> (Sandbox, PathBuf) {
    let (sandbox, repo) = Sandbox::with_repository();
    fs::write(
        repo.join("mise.toml"),
        format!("[tasks.lint]\nrun = 'echo got:'\nquiet = true\n{sources}\ntags = [{tags}]\n"),
    )
    .unwrap();
    for file in files {
        write(&repo, file, "before");
    }
    sandbox.git(&repo, &["add", "."]);
    // Empty when the developer's global gitignore excludes `mise.toml`.
    sandbox.commit(&repo);
    (sandbox, repo)
}

fn write(repo: &Path, file: &str, content: &str) {
    let path = repo.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

/// Change and stage these files.
fn stage(sandbox: &Sandbox, repo: &Path, files: &[&str]) {
    for file in files {
        write(repo, file, "after");
    }
    sandbox.git(repo, &["add", "."]);
}

/// The arguments of the task, or `None` when it did not run.
fn received(sandbox: &Sandbox, repo: &Path, event: &str) -> Option<Vec<String>> {
    let output = sandbox.mh_ok(repo, &["--verbose", "run", event]);
    let line = output.lines().find_map(|line| line.split_once("got:"))?.1;
    Some(line.split_whitespace().map(ToOwned::to_owned).collect())
}

fn files(names: &[&str]) -> Option<Vec<String>> {
    Some(names.iter().map(ToString::to_string).collect())
}

const SOURCES: &str = r#"sources = ["src/**", "pyproject.toml"]"#;

#[rstest]
#[case::staged(r#""hook:pre-commit", "hook:types:python""#, &["src/a.py"])]
#[case::all(
    r#""hook:pre-commit", "hook:files:all", "hook:types:python""#,
    &["src/a.py", "src/b.py"]
)]
#[case::none(r#""hook:pre-commit", "hook:files:none", "hook:types:python""#, &[])]
fn only_files_of_the_type_start_the_task_and_are_passed(
    #[case] tags: &str,
    #[case] expected: &[&str],
) {
    let committed = ["src/a.py", "src/b.py", "src/data.json", "pyproject.toml"];
    let (sandbox, repo) = repository(SOURCES, tags, &committed);

    stage(&sandbox, &repo, &["pyproject.toml", "src/data.json"]);
    assert_eq!(received(&sandbox, &repo, "pre-commit"), None);

    stage(&sandbox, &repo, &["src/a.py"]);
    assert_eq!(received(&sandbox, &repo, "pre-commit"), files(expected));
}

#[test]
fn a_task_without_a_type_receives_every_source() {
    let (sandbox, repo) = repository(SOURCES, r#""hook:pre-commit""#, &[]);

    stage(&sandbox, &repo, &["pyproject.toml", "src/a.py"]);

    assert_eq!(
        received(&sandbox, &repo, "pre-commit"),
        files(&["pyproject.toml", "src/a.py"])
    );
}

#[test]
fn a_file_of_the_type_outside_of_the_sources_does_not_start_the_task() {
    let tags = r#""hook:pre-commit", "hook:files:none", "hook:types:python""#;
    let (sandbox, repo) = repository(SOURCES, tags, &[]);

    // One file satisfies the type and the other one the sources.
    stage(&sandbox, &repo, &["other/a.py", "pyproject.toml"]);

    assert_eq!(received(&sandbox, &repo, "pre-commit"), None);
}

#[test]
fn several_types_are_alternatives() {
    let tags = r#""hook:pre-commit", "hook:types:javascript", "hook:types:typescript""#;
    let (sandbox, repo) = repository("", tags, &[]);

    stage(&sandbox, &repo, &["a.js", "b.ts", "c.css", "unknown"]);

    assert_eq!(
        received(&sandbox, &repo, "pre-commit"),
        files(&["a.js", "b.ts"])
    );
}

#[test]
fn a_type_is_enough_to_skip_a_task_without_files_or_sources() {
    let tags = r#""hook:pre-commit", "hook:files:none", "hook:types:python""#;
    let (sandbox, repo) = repository("", tags, &[]);

    stage(&sandbox, &repo, &["a.md"]);
    assert_eq!(received(&sandbox, &repo, "pre-commit"), None);

    stage(&sandbox, &repo, &["a.py"]);
    assert_eq!(received(&sandbox, &repo, "pre-commit"), files(&[]));
}

#[rstest]
#[case::staged("staged", None)]
#[case::all("all", Some(vec!["b.py".to_owned()]))]
#[case::none("none", Some(vec![]))]
fn a_deleted_file_keeps_its_type(#[case] policy: &str, #[case] expected: Option<Vec<String>>) {
    let tags = format!(r#""hook:pre-commit", "hook:files:{policy}", "hook:types:python""#);
    let (sandbox, repo) = repository("", &tags, &["a.py", "b.py", "c.md"]);

    sandbox.git(&repo, &["rm", "--quiet", "a.py"]);

    assert_eq!(received(&sandbox, &repo, "pre-commit"), expected);
}

#[rstest]
#[case::same_type("a.py", "b.py", Some(vec!["b.py".to_owned()]))]
#[case::to_the_type("a.txt", "a.py", Some(vec!["a.py".to_owned()]))]
// The deletion has the type, but no file is left to pass.
#[case::from_the_type("a.py", "a.txt", None)]
fn a_renamed_file_is_passed_when_its_new_name_has_the_type(
    #[case] old: &str,
    #[case] new: &str,
    #[case] expected: Option<Vec<String>>,
) {
    let tags = r#""hook:pre-commit", "hook:types:python""#;
    let (sandbox, repo) = repository("", tags, &[old]);

    sandbox.git(&repo, &["mv", old, new]);

    assert_eq!(received(&sandbox, &repo, "pre-commit"), expected);
}

#[test]
fn a_task_of_a_nested_project_receives_paths_relative_to_it() {
    let settings = "dir = 'services/api'\nsources = ['**/*', 'pyproject.toml']";
    let tags = r#""hook:pre-commit", "hook:types:python""#;
    let (sandbox, repo) = repository(settings, tags, &["services/api/pyproject.toml"]);

    stage(
        &sandbox,
        &repo,
        &["services/api/pyproject.toml", "services/worker/b.py"],
    );
    assert_eq!(received(&sandbox, &repo, "pre-commit"), None);

    stage(&sandbox, &repo, &["services/api/src/a.py"]);
    assert_eq!(
        received(&sandbox, &repo, "pre-commit"),
        files(&["src/a.py"])
    );
}

#[test]
fn a_type_filters_the_files_of_pre_push() {
    let tags = r#""hook:pre-push", "hook:files:all", "hook:types:python""#;
    let (sandbox, repo) = repository("", tags, &["a.py", "b.md"]);

    assert_eq!(received(&sandbox, &repo, "pre-push"), files(&["a.py"]));
}
