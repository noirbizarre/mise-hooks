//! `mh` without `run`, without an event, and with `--all`.
//!
//! On Unix only, like the tests of `mh run` with an event.
#![cfg(unix)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use predicates::prelude::*;
use predicates::str::{contains, is_empty};
use pretty_assertions::assert_eq;
use rstest::rstest;

use common::Sandbox;

/// A task that adds a line with its event and its arguments to `<name>.runs`.
fn recorder(name: &str, extra: &str) -> String {
    format!(
        r#"
[tasks.{name}]
run = '''
#!/bin/sh
echo "${{MH_EVENT-none}}:" "$@" >> "$MISE_PROJECT_ROOT/{name}.runs"
'''
{extra}
"#
    )
}

/// One line per run of a recorder.
fn runs(repo: &Path, name: &str) -> Vec<String> {
    fs::read_to_string(repo.join(format!("{name}.runs")))
        .unwrap_or_default()
        .lines()
        .map(ToOwned::to_owned)
        .collect()
}

/// A repository that tracks `old.py` and `doc.md`, with `new.py` staged and
/// `untracked.py` left out.
fn repository(config: &str) -> (Sandbox, PathBuf) {
    let (sandbox, repo) = Sandbox::with_repository();
    fs::write(repo.join("mise.toml"), config).unwrap();
    for file in ["old.py", "doc.md", "new.py", "untracked.py"] {
        fs::write(repo.join(file), file).unwrap();
    }
    sandbox.git(&repo, &["add", "old.py", "doc.md"]);
    sandbox.git(&repo, &["commit", "--quiet", "-m", "files"]);
    sandbox.git(&repo, &["add", "new.py"]);
    (sandbox, repo)
}

const LINT: &str = "sources = ['*.py']\ntags = ['hook:pre-commit', 'hook:pre-push']";

#[rstest]
#[case::event(&["pre-commit"], "pre-commit: new.py")]
#[case::run_event(&["run", "pre-commit"], "pre-commit: new.py")]
#[case::nothing(&[], "none: new.py")]
#[case::run(&["run"], "none: new.py")]
#[case::all(&["-a"], "none: new.py old.py")]
#[case::run_all(&["run", "--all"], "none: new.py old.py")]
#[case::event_all(&["--all", "pre-commit"], "pre-commit: new.py old.py")]
fn a_task_of_two_events_runs_once_with_the_files_of_the_command(
    #[case] args: &[&str],
    #[case] expected: &str,
) {
    let (sandbox, repo) = repository(&recorder("lint", LINT));

    // An event left by a hook that would run this command must not remain.
    sandbox
        .mh(&repo, args)
        .env("MH_EVENT", "pre-push")
        .assert()
        .success();

    assert_eq!(runs(&repo, "lint"), [expected]);
}

#[rstest]
#[case::staged(&[], ["none: new.py", "none: doc.md new.py old.py", "none:"])]
#[case::all(&["-a"], ["none: doc.md new.py old.py", "none: doc.md new.py old.py", "none:"])]
fn each_policy_is_kept_without_an_event(#[case] args: &[&str], #[case] expected: [&str; 3]) {
    let names = ["staged", "all", "none"];
    let config: String = names
        .iter()
        .map(|name| {
            recorder(
                name,
                &format!("tags = ['hook:pre-commit', 'hook:files:{name}']"),
            )
        })
        .collect();
    let (sandbox, repo) = repository(&config);

    sandbox.mh(&repo, args).assert().success();

    assert_eq!(names.map(|name| runs(&repo, name).join("|")), expected);
}

#[test]
fn sources_and_types_decide_for_every_event() {
    let config = [
        recorder("docs", "sources = ['*.md']\ntags = 'hook:pre-push'"),
        recorder("python", "sources = ['*.py']\ntags = 'hook:pre-push'"),
        recorder("typed", "tags = ['hook:pre-commit', 'hook:types:markdown']"),
        recorder("absent", "sources = ['*.rs']\ntags = 'hook:pre-push'"),
    ]
    .concat();
    let (sandbox, repo) = repository(&config);
    let count = || ["docs", "python", "typed", "absent"].map(|name| runs(&repo, name).len());

    sandbox.mh(&repo, &[]).assert().success();
    assert_eq!(count(), [0, 1, 0, 0]);

    // Mise already ran `python` for the same version of its sources.
    sandbox.mh(&repo, &["-a"]).assert().success();
    assert_eq!(count(), [1, 1, 1, 0]);
}

#[test]
fn a_push_task_still_ignores_its_sources_when_its_event_is_named() {
    let task = recorder("absent", "sources = ['*.rs']\ntags = 'hook:pre-push'");
    let (sandbox, repo) = repository(&task);

    sandbox.mh(&repo, &["-a", "pre-push"]).assert().success();

    assert_eq!(runs(&repo, "absent"), ["pre-push:"]);
}

#[test]
fn a_task_that_needs_a_commit_message_is_left_out_with_a_message() {
    let config = [
        recorder("message", "tags = 'hook:commit-msg'"),
        recorder("lint", LINT),
    ]
    .concat();
    let (sandbox, repo) = repository(&config);

    for args in [&[][..], &["-a"]] {
        sandbox
            .mh(&repo, args)
            .assert()
            .success()
            .stderr(contains("message skipped"));
    }

    assert!(runs(&repo, "message").is_empty());
    assert_eq!(runs(&repo, "lint").len(), 2);
}

#[rstest]
#[case::no_task("", &[], "on the staged files")]
#[case::no_task_all("", &["-a"], "on the files of the repository")]
#[case::no_file("[tasks.a]\nrun = 'exit 1'\nsources = ['*.rs']\ntags = 'hook:pre-commit'", &[], "on the staged files")]
#[case::no_file_all("[tasks.a]\nrun = 'exit 1'\nsources = ['*.rs']\ntags = 'hook:pre-commit'", &["-a"], "on the files of the repository")]
fn a_command_without_a_task_to_run_succeeds_and_says_so(
    #[case] config: &str,
    #[case] args: &[&str],
    #[case] message: &str,
) {
    let (sandbox, repo) = repository(config);

    sandbox
        .mh(&repo, args)
        .assert()
        .success()
        .stdout(is_empty())
        .stderr(contains("No task to run").and(contains(message)));
}

#[test]
fn the_environment_selects_the_events_without_an_event() {
    let config = [
        recorder("commit", "tags = 'hook:pre-commit'"),
        recorder("push", "tags = 'hook:pre-push'"),
    ]
    .concat();
    let (sandbox, repo) = repository(&config);

    sandbox
        .mh(&repo, &[])
        .env("MH_HOOKS", "skip:pre-push")
        .assert()
        .success()
        .stderr(contains("pre-push skipped by MH_HOOKS"));
    sandbox
        .mh(&repo, &["-a"])
        .env("MH_HOOKS", "off")
        .assert()
        .success();

    assert_eq!(runs(&repo, "commit").len(), 1);
    assert!(runs(&repo, "push").is_empty());
}

#[test]
fn all_the_files_are_checked_after_a_run_on_some_of_them() {
    // The cache of Mise must not take the staged files for the whole project.
    let (sandbox, repo) = repository(&recorder("lint", LINT));

    sandbox.mh(&repo, &["pre-commit"]).assert().success();
    sandbox.mh(&repo, &["-a"]).assert().success();

    assert_eq!(
        runs(&repo, "lint"),
        ["pre-commit: new.py", "none: new.py old.py"]
    );
}

#[test]
fn a_file_that_a_task_modifies_fails_a_run_on_all_the_files() {
    let (sandbox, repo) = repository(
        "[tasks.format]\nrun = 'echo formatted > old.py'\ntags = ['hook:pre-commit', 'hook:files:none']",
    );

    sandbox
        .mh(&repo, &["-a"])
        .assert()
        .failure()
        .stderr(contains("mise_hooks::run::files_modified").and(contains("old.py")));
}

#[test]
fn a_push_task_that_read_an_old_version_is_run_again_after_the_commit() {
    // The test reads the file before the formatter changes it, and ends after:
    // Mise then records the new version for a task that read the old one.
    let config = r#"
[tasks.format]
run = "sleep 0.3; echo formatted > new.py"
tags = ["hook:pre-commit", "hook:files:none"]

[tasks.test]
run = "cat new.py >> read.txt; echo >> read.txt; sleep 1"
sources = ["*.py"]
tags = "hook:pre-push"
"#;
    let (sandbox, repo) = repository(config);
    let read = || fs::read_to_string(repo.join("read.txt")).unwrap();

    sandbox.mh(&repo, &[]).assert().failure();
    assert_eq!(read(), "new.py\n");

    // The commit does not run the test, so it must still run on the push.
    sandbox.git(&repo, &["add", "new.py"]);
    sandbox.mh(&repo, &["pre-commit"]).assert().success();
    sandbox.mh(&repo, &["pre-push"]).assert().success();
    assert_eq!(read(), "new.py\nformatted\n\n");

    // Only once: the cache is useful again.
    sandbox.mh(&repo, &["pre-push"]).assert().success();
    assert_eq!(read(), "new.py\nformatted\n\n");
}

#[rstest]
#[case::all(&["-a", "list"])]
#[case::event(&["pre-commit", "list"])]
fn arguments_of_run_before_another_subcommand_are_refused(#[case] args: &[&str]) {
    let (sandbox, repo) = repository("");

    sandbox
        .mh(&repo, args)
        .assert()
        .code(2)
        .stderr(contains("cannot be used before a subcommand"));
}

#[test]
fn an_unknown_event_lists_the_known_ones() {
    let sandbox = Sandbox::new();

    sandbox
        .mh(sandbox.root(), &["post-commit"])
        .assert()
        .code(2)
        .stderr(contains("pre-commit, pre-merge-commit").and(contains("post-rewrite")));
}
