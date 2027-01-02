//! `mh run`: which files reach which task.
//!
//! On Unix only, for `printf` and for names that Windows does not allow. The
//! tests of `mh install` run tasks through real hooks on every platform.
#![cfg(unix)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use predicates::prelude::*;
use predicates::str::{contains, is_empty};
use pretty_assertions::assert_eq;
use rstest::rstest;

use common::Sandbox;

/// A repository with this `mise.toml`.
fn repository(config: &str) -> (Sandbox, PathBuf) {
    let (sandbox, repo) = Sandbox::with_repository();
    fs::write(repo.join("mise.toml"), config).unwrap();
    (sandbox, repo)
}

/// A `pre-commit` task that writes its arguments to `<name>.args`, one per
/// line, between brackets.
fn recorder(name: &str, extra: &str) -> String {
    format!(
        r#"
[tasks.{name}]
run = '''
#!/bin/sh
for arg in "$@"; do printf '[%s]\n' "$arg"; done > "$MISE_PROJECT_ROOT/{name}.args"
'''
{extra}
"#
    )
}

/// What a recorder received, or `None` when it did not run.
fn received(repo: &Path, name: &str) -> Option<Vec<String>> {
    let content = fs::read_to_string(repo.join(format!("{name}.args"))).ok()?;
    Some(
        content
            .split_terminator("]\n")
            .map(|arg| arg.strip_prefix('[').unwrap().to_owned())
            .collect(),
    )
}

fn write(repo: &Path, files: &[&str]) {
    for file in files {
        let path = repo.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, file).unwrap();
    }
}

fn pre_commit(sandbox: &Sandbox, repo: &Path) {
    sandbox.mh(repo, &["run", "pre-commit"]).assert().success();
}

/// A repository whose last commit has `src/{kept,deleted,renamed}.py`, and
/// whose next one changes, adds, deletes and renames files.
fn with_changes(config: &str) -> (Sandbox, PathBuf) {
    let (sandbox, repo) = repository(config);
    write(
        &repo,
        &["src/kept.py", "src/deleted.py", "src/renamed.py", "doc.md"],
    );
    sandbox.git(&repo, &["add", "src", "doc.md"]);
    sandbox.git(&repo, &["commit", "--quiet", "-m", "files"]);

    write(&repo, &["src/added.py", "other.md"]);
    sandbox.git(&repo, &["add", "src/added.py", "other.md"]);
    sandbox.git(&repo, &["rm", "--quiet", "src/deleted.py"]);
    sandbox.git(&repo, &["mv", "src/renamed.py", "src/new.py"]);
    // Neither of these is part of the commit.
    write(&repo, &["src/untracked.py"]);
    fs::write(repo.join("src/kept.py"), "unstaged").unwrap();
    (sandbox, repo)
}

#[rstest]
#[case::staged("staged", Some(vec!["src/added.py", "src/new.py"]))]
#[case::all("all", Some(vec!["src/added.py", "src/kept.py", "src/new.py"]))]
#[case::none("none", Some(vec![]))]
fn each_policy_passes_its_files(#[case] policy: &str, #[case] expected: Option<Vec<&str>>) {
    let config = recorder(
        "lint",
        &format!("sources = ['src/**/*.py']\ntags = ['hook:pre-commit', 'hook:files:{policy}']"),
    );
    let (sandbox, repo) = with_changes(&config);

    pre_commit(&sandbox, &repo);

    let received = received(&repo, "lint");
    let received = received
        .as_ref()
        .map(|files| files.iter().map(String::as_str).collect());
    assert_eq!(received, expected);
}

#[test]
fn a_task_without_sources_receives_every_staged_file() {
    let (sandbox, repo) = with_changes(&recorder("lint", "tags = 'hook:pre-commit'"));

    pre_commit(&sandbox, &repo);

    assert_eq!(
        received(&repo, "lint").unwrap(),
        ["other.md", "src/added.py", "src/new.py"]
    );
}

#[test]
fn a_task_without_relevant_files_is_skipped() {
    let config = ["staged", "all", "none"]
        .map(|policy| {
            recorder(
                policy,
                &format!(
                    "sources = ['src/**/*.py']\ntags = ['hook:pre-commit', 'hook:files:{policy}']"
                ),
            )
        })
        .concat();
    let (sandbox, repo) = repository(&config);
    write(&repo, &["src/kept.py"]);
    sandbox.git(&repo, &["add", "src"]);
    sandbox.git(&repo, &["commit", "--quiet", "-m", "files"]);
    write(&repo, &["doc.md"]);
    sandbox.git(&repo, &["add", "doc.md"]);

    pre_commit(&sandbox, &repo);

    for policy in ["staged", "all", "none"] {
        assert_eq!(received(&repo, policy), None, "{policy}");
    }
}

#[test]
fn a_deletion_alone_only_runs_tasks_that_do_not_need_the_file() {
    let config = ["staged", "all", "none"]
        .map(|policy| {
            recorder(
                policy,
                &format!(
                    "sources = ['src/**/*.py']\ntags = ['hook:pre-commit', 'hook:files:{policy}']"
                ),
            )
        })
        .concat();
    let (sandbox, repo) = repository(&config);
    write(&repo, &["src/kept.py", "src/deleted.py"]);
    sandbox.git(&repo, &["add", "src"]);
    sandbox.git(&repo, &["commit", "--quiet", "-m", "files"]);
    sandbox.git(&repo, &["rm", "--quiet", "src/deleted.py"]);

    pre_commit(&sandbox, &repo);

    assert_eq!(received(&repo, "staged"), None);
    assert_eq!(received(&repo, "all").unwrap(), ["src/kept.py"]);
    assert_eq!(received(&repo, "none").unwrap(), [""; 0]);
}

#[test]
fn unusual_names_reach_the_task_unchanged() {
    let (sandbox, repo) = repository(&recorder("lint", "tags = 'hook:pre-commit'"));
    let names = [
        "$HOME `id`.py",
        "a b.py",
        "new\nline.py",
        "quo'te\".py",
        "{{ braces }}.py",
        "é.py",
    ];
    write(&repo, &names);
    // Mise and the tools behind it would read these as options or separators.
    write(&repo, &["--help", ":::"]);
    let mut args = vec!["add", "--"];
    args.extend(names);
    args.extend(["--help", "./:::"]);
    sandbox.git(&repo, &args);

    pre_commit(&sandbox, &repo);

    let mut expected = vec!["./--help", "./:::"];
    expected.extend(names);
    let mut received = received(&repo, "lint").unwrap();
    received.sort();
    expected.sort_unstable();
    assert_eq!(received, expected);
}

// macOS refuses to create such a name.
#[cfg(target_os = "linux")]
#[test]
fn a_name_that_mise_would_change_is_refused() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let (sandbox, repo) = repository(&recorder("lint", "tags = 'hook:pre-commit'"));
    fs::write(repo.join(OsStr::from_bytes(b"a\xff.py")), "").unwrap();
    sandbox.git(&repo, &["add", "."]);

    sandbox
        .mh(&repo, &["run", "pre-commit"])
        .assert()
        .failure()
        .stderr(contains("mise_hooks::run::path_not_utf8"));
    assert_eq!(received(&repo, "lint"), None);
}

#[test]
fn paths_and_sources_start_from_the_directory_of_the_task() {
    let config = recorder(
        "lint",
        "dir = 'app'\nsources = ['*.py', '../shared/*.py', '{{config_root}}/top.py']\ntags = 'hook:pre-commit'",
    );
    let (sandbox, repo) = repository(&config);
    write(
        &repo,
        &["app/a.py", "app/deep/b.py", "shared/c.py", "d.py", "top.py"],
    );
    sandbox.git(&repo, &["add", "app", "shared", "d.py", "top.py"]);

    pre_commit(&sandbox, &repo);

    assert_eq!(
        received(&repo, "lint").unwrap(),
        ["a.py", "../shared/c.py", "../top.py"]
    );
}

#[test]
fn the_command_works_from_a_subdirectory() {
    let (sandbox, repo) = repository(&recorder(
        "lint",
        "sources = ['src/*.py']\ntags = 'hook:pre-commit'",
    ));
    write(&repo, &["src/a.py"]);
    sandbox.git(&repo, &["add", "src"]);

    pre_commit(&sandbox, &repo.join("src"));

    assert_eq!(received(&repo, "lint").unwrap(), ["src/a.py"]);
}

#[test]
fn a_file_changed_again_is_checked_again() {
    let (sandbox, repo) = repository(
        "[tasks.lint]\nrun = 'echo checked'\nsources = ['**/*.py']\ntags = 'hook:pre-commit'\n",
    );
    write(&repo, &["src/.hidden/a.py"]);
    sandbox.git(&repo, &["add", "src"]);
    let run = || {
        let args = ["--verbose", "run", "pre-commit"];
        sandbox.mh_ok(&repo, &args)
    };
    assert!(run().contains("checked"));

    fs::write(repo.join("src/.hidden/a.py"), "changed").unwrap();
    sandbox.git(&repo, &["add", "src"]);

    assert!(run().contains("checked"));
}

#[test]
fn every_task_runs_and_the_exit_code_of_the_failure_is_kept() {
    let mut config = recorder("slow", "tags = 'hook:pre-push'\ndepends = 'wait'");
    config.push_str(
        "[tasks.wait]\nrun = 'sleep 0.3'\n[tasks.fail]\nrun = 'exit 3'\ntags = 'hook:pre-push'\n",
    );
    let (sandbox, repo) = repository(&config);

    sandbox.mh(&repo, &["run", "pre-push"]).assert().code(3);

    assert_eq!(received(&repo, "slow").unwrap(), [""; 0]);
}

#[test]
fn an_event_without_task_does_nothing() {
    let (sandbox, repo) = repository("");

    sandbox
        .mh(&repo, &["run", "pre-commit"])
        .assert()
        .success()
        .stdout(is_empty())
        .stderr(is_empty());
}

/// A formatter, with the command that follows the change.
fn formatter(then: &str) -> String {
    format!(
        "[tasks.format]\nrun = '''\n#!/bin/sh\nfor f in \"$@\"; do echo formatted > \"$f\"; done\n{then}\n'''\ntags = 'hook:pre-commit'\n"
    )
}

#[test]
fn a_task_that_modifies_a_staged_file_stops_the_commit() {
    let (sandbox, repo) = repository(&formatter(""));
    sandbox.mh_ok(&repo, &["install"]);
    write(&repo, &["a.py"]);
    sandbox.git(&repo, &["add", "a.py"]);

    sandbox
        .git_command(&repo, &["commit", "-m", "test"])
        .assert()
        .failure()
        .stderr(contains("mise_hooks::run::staged_files_modified").and(contains("a.py")));

    // The changes are left for the user, who can review and add them.
    assert_eq!(
        fs::read_to_string(repo.join("a.py")).unwrap(),
        "formatted\n"
    );
    sandbox.git(&repo, &["add", "a.py"]);
    sandbox.git(&repo, &["commit", "--quiet", "-m", "test"]);
}

/// A formatter that writes while a linter, which refuses the result, still
/// runs: Mise then records the new content for a linter that saw the old one.
const OVERLAP: &str = r#"
[tasks.format]
run = """
#!/bin/sh
sleep 0.2; for f in "$@"; do echo formatted > "$f"; done
"""
sources = ["*.py"]
tags = "hook:pre-commit"

[tasks.lint]
run = """
#!/bin/sh
content=$(cat "$@"); sleep 0.5; [ "$content" != formatted ]
"""
sources = ["*.py"]
tags = "hook:pre-commit"
"#;

#[test]
fn a_version_that_the_linter_did_not_read_is_checked_on_the_next_commit() {
    let (sandbox, repo) = repository(OVERLAP);
    write(&repo, &["a.py"]);
    sandbox.git(&repo, &["add", "a.py"]);
    let run = || sandbox.mh(&repo, &["run", "pre-commit"]).assert().failure();
    run().stderr(contains("staged_files_modified"));

    // Another commit in between must not make mh forget.
    sandbox.git(&repo, &["reset", "--quiet"]);
    fs::write(repo.join("b.txt"), "").unwrap();
    sandbox.git(&repo, &["add", "b.txt"]);
    pre_commit(&sandbox, &repo);
    sandbox.git(&repo, &["reset", "--quiet"]);

    sandbox.git(&repo, &["add", "a.py"]);
    run()
        .code(1)
        .stderr(contains("staged_files_modified").not());
}

#[test]
fn the_cache_of_mise_is_used_again_after_the_recheck() {
    // Like real formatters, it does not write a file that is already formatted.
    // Mise would see the new modification time as a change.
    let (sandbox, repo) = repository(
        r#"
[tasks.format]
run = """
#!/bin/sh
echo formatter ran
grep -q formatted "$1" || echo formatted > "$1"
"""
sources = ["*.py"]
tags = "hook:pre-commit"
"#,
    );
    write(&repo, &["a.py"]);
    sandbox.git(&repo, &["add", "a.py"]);
    sandbox.mh(&repo, &["run", "pre-commit"]).assert().failure();
    sandbox.git(&repo, &["add", "a.py"]);

    let recheck = sandbox.mh_ok(&repo, &["-v", "run", "pre-commit"]);
    let cached = sandbox.mh_ok(&repo, &["-v", "run", "pre-commit"]);

    assert!(recheck.contains("formatter ran"), "{recheck}");
    assert!(!cached.contains("formatter ran"), "{cached}");
    assert!(!repo.join(".git/mise-hooks-recheck").exists());
}

#[test]
fn a_task_that_stages_its_own_changes_does_not_stop_the_commit() {
    let (sandbox, repo) = repository(&formatter("git add \"$@\""));
    write(&repo, &["a.py"]);
    sandbox.git(&repo, &["add", "a.py"]);

    pre_commit(&sandbox, &repo);
}

#[test]
fn changes_left_out_of_the_commit_by_the_user_are_not_an_error() {
    let (sandbox, repo) = repository(&recorder("lint", "tags = 'hook:pre-commit'"));
    write(&repo, &["a.py"]);
    sandbox.git(&repo, &["add", "a.py"]);
    fs::write(repo.join("a.py"), "unstaged").unwrap();

    pre_commit(&sandbox, &repo);

    assert_eq!(received(&repo, "lint").unwrap(), ["a.py"]);
}

#[test]
fn a_skipped_event_needs_neither_mise_nor_git() {
    let sandbox = Sandbox::new();

    sandbox
        .mh(sandbox.root(), &["run", "pre-commit"])
        .env("PATH", sandbox.root())
        .env("MH_HOOKS", "off")
        .assert()
        .success()
        .stdout(is_empty())
        .stderr("mise-hooks: pre-commit skipped by MH_HOOKS=off\n");
}

#[test]
fn commit_msg_tasks_read_the_message_every_time() {
    // `sources` never change here, so Mise alone would skip the second run.
    let (sandbox, repo) = repository(
        "[tasks.message]\nrun = 'cat \"$MH_COMMIT_MSG_FILE\"; pwd'\ndir = 'sub'\nsources = ['*.txt']\ntags = 'hook:commit-msg'\n",
    );
    write(&repo, &["sub/a.txt"]);
    sandbox.mh_ok(&repo, &["install"]);

    for message in ["first message", "second message"] {
        let assert = sandbox
            .git_command(
                &repo,
                &["commit", "--quiet", "--allow-empty", "-m", message],
            )
            .env("MH_VERBOSE", "1")
            .assert()
            .success();
        let output = String::from_utf8(assert.get_output().stderr.clone()).unwrap();
        assert!(output.contains(message), "{output}");
    }
}

#[test]
fn pre_push_tasks_all_read_the_refs() {
    let task = |name: &str| {
        format!(
            "[tasks.{name}]\nrun = 'echo {name} $MH_PUSH_REMOTE $MH_PUSH_URL $(cat \"$MH_PUSH_REFS_FILE\")'\ntags = 'hook:pre-push'\n"
        )
    };
    let (sandbox, repo) = repository(&[task("one"), task("two")].concat());
    let refs = "refs/heads/a 1 refs/heads/a 0";

    let assert = sandbox
        .mh(&repo, &["-v", "run", "pre-push", "--", "origin", "url"])
        .write_stdin(format!("{refs}\n"))
        .assert()
        .success();

    let output = String::from_utf8_lossy(&assert.get_output().stdout).into_owned();
    for name in ["one", "two"] {
        let expected = format!("{name} origin url {refs}");
        assert!(output.contains(&expected), "{output}");
    }
}

#[test]
fn an_all_commit_checks_the_files_it_adds() {
    let (sandbox, repo) = repository(&recorder("lint", "tags = 'hook:pre-commit'\ndir = 'src'"));
    write(&repo, &["src/a.py", "src/b.py"]);
    sandbox.git(&repo, &["add", "src"]);
    sandbox.git(&repo, &["commit", "--quiet", "-m", "files"]);
    sandbox.mh_ok(&repo, &["install"]);
    fs::write(repo.join("src/a.py"), "changed").unwrap();

    // Git uses a temporary index here, which only the environment names.
    sandbox.git(&repo, &["commit", "--quiet", "--all", "-m", "test"]);

    assert_eq!(received(&repo, "lint").unwrap(), ["a.py"]);
}
