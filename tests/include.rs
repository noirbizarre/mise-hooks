//! `hook:include-changes`: which changes of the tasks the commit includes.
//!
//! On Unix only, for the shell scripts of the tasks.
#![cfg(unix)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use predicates::prelude::*;
use predicates::str::contains;
use pretty_assertions::assert_eq;
use rstest::rstest;

use common::Sandbox;

/// Counts its runs, and leaves the files that are already formatted, like real
/// formatters.
const FORMAT: &str = r#"
[tasks.format]
run = '''
#!/bin/sh
echo run >> "$MISE_PROJECT_ROOT/format.runs"
for f in "$@"; do grep -q formatted "$f" || echo formatted > "$f"; done
'''
sources = ["*.py"]
tags = ["hook:pre-commit", "hook:pre-merge-commit", "hook:include-changes"]
"#;

/// A repository with hooks, and a first commit with `a.py` and `b.py`.
fn repository(config: &str) -> (Sandbox, PathBuf) {
    let (sandbox, repo) = Sandbox::with_repository();
    for file in ["a.py", "b.py"] {
        fs::write(repo.join(file), "formatted first\n").unwrap();
    }
    sandbox.git(&repo, &["add", "."]);
    sandbox.git(&repo, &["commit", "--quiet", "-m", "files"]);
    fs::write(repo.join("mise.toml"), config).unwrap();
    sandbox.mh_ok(&repo, &["install"]);
    (sandbox, repo)
}

fn change(sandbox: &Sandbox, repo: &Path, file: &str) {
    fs::write(repo.join(file), "changed\n").unwrap();
    sandbox.git(repo, &["add", file]);
}

fn git(sandbox: &Sandbox, repo: &Path, args: &[&str]) -> String {
    String::from_utf8(sandbox.git(repo, args).stdout).unwrap()
}

/// The commit stops, and neither the commit nor the index has the change.
fn assert_stopped(sandbox: &Sandbox, repo: &Path, args: &[&str]) {
    sandbox
        .git_command(repo, args)
        .assert()
        .failure()
        .stderr(contains("mise_hooks::run::staged_files_modified").and(contains("a.py")));
    assert_eq!(
        git(sandbox, repo, &["show", "HEAD:a.py"]),
        "formatted first\n"
    );
}

#[rstest]
#[case::staged(&["commit", "-m", "test"])]
// Git uses a temporary index, which becomes the one of the user.
#[case::all(&["commit", "--all", "-m", "test"])]
fn the_commit_includes_the_changes_after_a_second_run(#[case] args: &[&str]) {
    let (sandbox, repo) = repository(FORMAT);
    change(&sandbox, &repo, "a.py");

    sandbox
        .git_command(&repo, args)
        .assert()
        .success()
        .stderr(contains("changes included in the commit:\n  a.py"));

    assert_eq!(git(&sandbox, &repo, &["show", "HEAD:a.py"]), "formatted\n");
    assert_eq!(git(&sandbox, &repo, &["status", "--short", "-uno"]), "");
    let runs = fs::read_to_string(repo.join("format.runs")).unwrap();
    assert_eq!(runs.lines().count(), 2);
    assert!(!repo.join(".git/mise-hooks-recheck").exists());
}

// Git writes the content of the merge commit before it runs the hook.
#[test]
fn a_merge_stops_and_the_commit_that_ends_it_includes_the_changes() {
    let (sandbox, repo) = repository(FORMAT);
    sandbox.git(&repo, &["checkout", "--quiet", "-b", "other"]);
    change(&sandbox, &repo, "a.py");
    sandbox.git(&repo, &["commit", "--quiet", "--no-verify", "-m", "a"]);
    sandbox.git(&repo, &["checkout", "--quiet", "-"]);

    assert_stopped(
        &sandbox,
        &repo,
        &["merge", "--no-ff", "-m", "merge", "other"],
    );
    assert_eq!(git(&sandbox, &repo, &["show", ":a.py"]), "changed\n");
    // Without the formatting on disk, so that the commit has a change to include.
    sandbox.git(&repo, &["checkout", "--quiet", "--", "a.py"]);

    sandbox.git(&repo, &["commit", "--quiet", "--no-edit"]);

    assert_eq!(git(&sandbox, &repo, &["show", "HEAD:a.py"]), "formatted\n");
    assert_eq!(git(&sandbox, &repo, &["status", "--short", "-uno"]), "");
}

#[test]
fn a_partly_staged_file_stops_the_commit() {
    let (sandbox, repo) = repository(FORMAT);
    change(&sandbox, &repo, "a.py");
    change(&sandbox, &repo, "b.py");
    fs::write(repo.join("a.py"), "left out\n").unwrap();

    assert_stopped(&sandbox, &repo, &["commit", "-m", "test"]);

    // Nothing is staged, not even the file that could have been.
    for file in [":a.py", ":b.py"] {
        assert_eq!(git(&sandbox, &repo, &["show", file]), "changed\n");
    }
}

#[test]
fn a_commit_of_paths_stops_and_keeps_the_index() {
    let (sandbox, repo) = repository(FORMAT);
    fs::write(repo.join("a.py"), "changed\n").unwrap();

    assert_stopped(&sandbox, &repo, &["commit", "-m", "test", "a.py"]);

    assert_eq!(
        git(&sandbox, &repo, &["show", ":a.py"]),
        "formatted first\n"
    );
}

#[rstest]
#[case::other_sources("sources = ['b.py']\ntags = ['hook:pre-commit', 'hook:include-changes']")]
#[case::other_type("tags = ['hook:pre-commit', 'hook:types:rust', 'hook:include-changes']")]
#[case::no_tag("tags = ['hook:pre-commit']")]
fn a_change_outside_of_the_files_of_the_tagged_tasks_stops_the_commit(#[case] other: &str) {
    let config = format!(
        "[tasks.other]\nrun = 'true'\n{other}\n{}",
        FORMAT.replace(", \"hook:include-changes\"", "")
    );
    let (sandbox, repo) = repository(&config);
    change(&sandbox, &repo, "a.py");
    change(&sandbox, &repo, "b.py");

    assert_stopped(&sandbox, &repo, &["commit", "-m", "test"]);
    assert_eq!(git(&sandbox, &repo, &["show", ":a.py"]), "changed\n");
}

#[rstest]
// The linter reads the file before the formatter changes it.
#[case::refused_by_an_overlapping_linter(
    r#"content=$(cat a.py); sleep 0.6; [ "$content" != formatted ]"#
)]
#[case::changed_by_every_run("sleep 0.3; echo formatted >> a.py")]
#[case::deleted("sleep 0.3; rm -f a.py")]
fn a_result_that_cannot_be_trusted_stops_the_commit(#[case] script: &str) {
    let config = format!(
        r#"{}
[tasks.second]
run = """
#!/bin/sh
{}
"""
sources = ["*.py"]
tags = ["hook:pre-commit"]
"#,
        FORMAT.replace("echo run", "sleep 0.1; echo run"),
        script
    );
    let (sandbox, repo) = repository(&config);
    change(&sandbox, &repo, "a.py");

    assert_stopped(&sandbox, &repo, &["commit", "-m", "test"]);

    assert_eq!(git(&sandbox, &repo, &["show", ":a.py"]), "changed\n");
    assert!(repo.join(".git/mise-hooks-recheck").exists());
}

#[test]
fn an_interruption_does_not_start_a_second_run() {
    // The parent of the script is Mise.
    let config = FORMAT.replace("; done", "; done; kill -KILL $PPID");
    let (sandbox, repo) = repository(&config);
    change(&sandbox, &repo, "a.py");

    assert_stopped(&sandbox, &repo, &["commit", "-m", "test"]);

    let runs = fs::read_to_string(repo.join("format.runs")).unwrap();
    assert_eq!(runs.lines().count(), 1);
}

#[test]
fn a_correction_that_fails_the_first_run_is_included() {
    let (sandbox, repo) = repository(
        r#"
[tasks.fix]
run = '''
#!/bin/sh
grep -q formatted "$1" && exit 0
echo formatted > "$1"; exit 1
'''
tags = ["hook:pre-commit", "hook:files:staged", "hook:types:python", "hook:include-changes"]
"#,
    );
    change(&sandbox, &repo, "a.py");

    sandbox.git(&repo, &["commit", "--quiet", "-m", "test"]);

    assert_eq!(git(&sandbox, &repo, &["show", "HEAD:a.py"]), "formatted\n");
}

#[test]
fn unusual_names_are_included_and_created_files_are_not() {
    let config = FORMAT.replace("echo run", "echo new > created.py; echo run");
    let (sandbox, repo) = repository(&config);
    let names = ["-n.py", "[a].py", "new\nline.py", "é b.py"];
    for name in names {
        fs::write(repo.join(name), "changed\n").unwrap();
    }
    sandbox.git(&repo, &["add", "--", "*.py"]);

    sandbox.git(&repo, &["commit", "--quiet", "-m", "test"]);

    for name in names {
        let file = format!("HEAD:{name}");
        assert_eq!(git(&sandbox, &repo, &["show", &file]), "formatted\n");
    }
    assert_eq!(
        git(&sandbox, &repo, &["status", "--short", "--", "created.py"]),
        "?? created.py\n"
    );
}

#[rstest]
#[case::without_an_event(&[], "staged_files_modified")]
#[case::all(&["--all", "pre-commit"], "files_modified")]
fn a_run_that_is_not_about_a_commit_never_stages(#[case] args: &[&str], #[case] code: &str) {
    let (sandbox, repo) = repository(FORMAT);
    change(&sandbox, &repo, "a.py");

    sandbox
        .mh(&repo, args)
        .assert()
        .failure()
        .stderr(contains(format!("mise_hooks::run::{code}")));

    assert_eq!(git(&sandbox, &repo, &["show", ":a.py"]), "changed\n");
}

#[test]
fn the_list_shows_where_the_changes_are_included() {
    let (sandbox, repo) =
        repository(&FORMAT.replace("\"hook:pre-merge-commit\"", "\"hook:pre-push\""));

    assert_eq!(
        sandbox.mh_ok(&repo, &["list"]),
        "pre-commit\n  format  staged files  *.py  includes changes\n\n\
         pre-push\n  format  no files      *.py\n"
    );
}
