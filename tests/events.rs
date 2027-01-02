//! The events beyond a commit and a push, through real Git operations.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use predicates::str::contains;
use pretty_assertions::assert_eq;
use rstest::rstest;

use common::{Sandbox, script};

/// A repository with these tasks, committed, and a script that tasks can call to
/// record what they read about their event.
fn repository(config: &str) -> (Sandbox, PathBuf) {
    let (sandbox, repo) = Sandbox::with_repository();
    script(
        &repo.join("record.sh"),
        r#"{
    printf '%s' "$MH_EVENT"
    for value in "$@"; do printf ' [%s]' "$value"; done
    echo
} >> events.log"#,
    );
    fs::write(repo.join("mise.toml"), config).unwrap();
    fs::write(repo.join(".gitignore"), "events.log\n").unwrap();
    fs::write(repo.join("file.txt"), "first\n").unwrap();
    sandbox.git(&repo, &["add", "."]);
    sandbox.git(&repo, &["commit", "--quiet", "-m", "first"]);
    (sandbox, repo)
}

/// A task of `event` that records the values of these variables.
fn task(event: &str, variables: &[&str]) -> String {
    let values: String = variables
        .iter()
        .map(|name| format!(r#" "${name}""#))
        .collect();
    format!("[tasks.{event}]\nrun = './record.sh{values}'\ntags = 'hook:{event}'\n")
}

/// What the tasks recorded since the last call.
fn events(repo: &Path) -> Vec<String> {
    let log = repo.join("events.log");
    let content = fs::read_to_string(&log).unwrap_or_default();
    let _ = fs::remove_file(log);
    content.lines().map(ToOwned::to_owned).collect()
}

fn head(sandbox: &Sandbox, repo: &Path) -> String {
    let output = sandbox.git(repo, &["rev-parse", "HEAD"]);
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

/// Commit a new file on a new branch, then go back to the previous one.
fn branch(sandbox: &Sandbox, repo: &Path, name: &str) {
    sandbox.git(repo, &["switch", "--quiet", "--create", name]);
    fs::write(repo.join(name), name).unwrap();
    sandbox.git(repo, &["add", name]);
    sandbox.git(repo, &["commit", "--quiet", "--no-verify", "-m", name]);
    sandbox.git(repo, &["switch", "--quiet", "-"]);
    events(repo);
}

// The scripts of these tasks need a POSIX shell, which Mise does not use on
// Windows.
#[cfg(unix)]
mod operations {
    use pretty_assertions::assert_eq;

    use super::{branch, contains, events, fs, head, repository, rstest, task};
    use predicates::prelude::PredicateBooleanExt;

    #[test]
    fn a_checkout_tells_its_tasks_what_changed() {
        let config = task(
            "post-checkout",
            &[
                "MH_CHECKOUT_PREVIOUS_HEAD",
                "MH_CHECKOUT_NEW_HEAD",
                "MH_CHECKOUT_IS_BRANCH",
            ],
        );
        let (sandbox, repo) = repository(&config);
        sandbox.mh_ok(&repo, &["install"]);
        let commit = head(&sandbox, &repo);

        sandbox.git(&repo, &["switch", "--quiet", "--create", "other"]);

        assert_eq!(
            events(&repo),
            [format!("post-checkout [{commit}] [{commit}] [1]")]
        );
    }

    #[test]
    fn a_failing_checkout_task_says_that_the_checkout_happened() {
        let (sandbox, repo) =
            repository("[tasks.broken]\nrun = 'exit 3'\ntags = 'hook:post-checkout'\n");
        sandbox.mh_ok(&repo, &["install"]);

        sandbox
            .git_command(&repo, &["switch", "--create", "other"])
            .assert()
            .failure()
            .stderr(contains(
                "post-checkout failed after Git completed the operation",
            ));

        let output = sandbox.git(&repo, &["branch", "--show-current"]);
        assert_eq!(output.stdout, b"other\n");
    }

    #[test]
    fn a_merge_runs_the_tasks_before_and_after_its_commit() {
        let config = [
            task("pre-merge-commit", &[]),
            task("prepare-commit-msg", &["MH_COMMIT_MSG_SOURCE"]),
            task("post-merge", &["MH_MERGE_IS_SQUASH"]),
        ]
        .concat();
        let (sandbox, repo) = repository(&config);
        sandbox.mh_ok(&repo, &["install"]);
        branch(&sandbox, &repo, "side");

        sandbox.git(&repo, &["merge", "--quiet", "--no-ff", "--no-edit", "side"]);

        assert_eq!(
            events(&repo),
            [
                // The file of the branch is the staged one.
                "pre-merge-commit [side]",
                "prepare-commit-msg [merge]",
                "post-merge [0]",
            ]
        );
    }

    #[test]
    fn a_failing_task_before_a_merge_commit_stops_it() {
        let (sandbox, repo) = repository(
            "[tasks.lint]\nrun = 'exit 3'\ntags = ['hook:pre-merge-commit', 'hook:files:none']\n",
        );
        sandbox.mh_ok(&repo, &["install"]);
        branch(&sandbox, &repo, "side");
        let commit = head(&sandbox, &repo);

        sandbox
            .git_command(&repo, &["merge", "--no-ff", "--no-edit", "side"])
            .assert()
            .failure()
            .stderr(contains("after Git completed").not());

        assert_eq!(head(&sandbox, &repo), commit);
    }

    #[test]
    fn a_file_modified_during_a_merge_is_checked_again_by_the_commit() {
        // The second task reads the version that the formatter replaces, and
        // Mise then records the new one for it.
        let config = r#"
[tasks.format]
run = "sleep 0.3; echo formatted > side"
tags = ["hook:pre-merge-commit", "hook:files:none"]

[tasks.lint]
run = "cat side >> read.txt; echo >> read.txt; sleep 1; true"
sources = ["side"]
tags = ["hook:pre-commit", "hook:pre-merge-commit"]
"#;
        let (sandbox, repo) = repository(config);
        sandbox.mh_ok(&repo, &["install"]);
        branch(&sandbox, &repo, "side");

        sandbox
            .git_command(&repo, &["merge", "--no-ff", "--no-edit", "side"])
            .assert()
            .failure()
            .stderr(contains("mise_hooks::run::staged_files_modified"));
        sandbox.git(&repo, &["add", "side"]);
        sandbox.git(&repo, &["commit", "--quiet", "--no-edit"]);

        let read = fs::read_to_string(repo.join("read.txt")).unwrap();
        assert_eq!(read, "side\nformatted\n\n");
    }

    #[test]
    fn an_amend_gives_the_rewritten_commits_to_its_tasks() {
        let config = r#"
[tasks.rewrite]
run = './record.sh "$MH_REWRITE_COMMAND" "$(cat "$MH_REWRITE_COMMITS_FILE")"'
tags = "hook:post-rewrite"
"#;
        let (sandbox, repo) = repository(config);
        sandbox.mh_ok(&repo, &["install"]);
        let before = head(&sandbox, &repo);

        sandbox.git(&repo, &["commit", "--quiet", "--amend", "-m", "again"]);

        let after = head(&sandbox, &repo);
        assert_eq!(
            events(&repo),
            [format!("post-rewrite [amend] [{before} {after}]")]
        );
    }

    #[test]
    fn a_rebase_can_be_refused() {
        let config = r#"
[tasks.guard]
run = './record.sh "$MH_REBASE_UPSTREAM" "$MH_REBASE_BRANCH"; exit 1'
tags = "hook:pre-rebase"
"#;
        let (sandbox, repo) = repository(config);
        branch(&sandbox, &repo, "side");
        sandbox.mh_ok(&repo, &["install"]);

        sandbox
            .git_command(&repo, &["rebase", "side"])
            .assert()
            .failure();

        assert_eq!(events(&repo), ["pre-rebase [side] []"]);
    }

    #[test]
    fn a_patch_runs_the_tasks_of_its_message_and_of_its_files() {
        let config = [
            "[tasks.message]\nrun = './record.sh \"$(head -n 1 \"$MH_COMMIT_MSG_FILE\")\"'\n",
            "tags = 'hook:applypatch-msg'\n",
            &task("pre-applypatch", &[]),
        ]
        .concat();
        let (sandbox, repo) = repository(&config);
        branch(&sandbox, &repo, "side");
        let patch = sandbox.git(&repo, &["format-patch", "--stdout", "-1", "side"]);
        let file = sandbox.path("side.patch");
        fs::write(&file, patch.stdout).unwrap();
        sandbox.mh_ok(&repo, &["install"]);

        sandbox.git(&repo, &["am", "--quiet", file.to_str().unwrap()]);

        assert_eq!(
            events(&repo),
            ["applypatch-msg [side]", "pre-applypatch [side]"]
        );
    }

    #[rstest]
    #[case::off(Some("off"), false, false)]
    #[case::only(Some("only:commit-msg"), false, true)]
    #[case::skip(Some("skip:commit-msg"), true, false)]
    #[case::unset(None, true, true)]
    fn the_environment_also_selects_the_events_of_a_task_that_always_runs(
        #[case] value: Option<&str>,
        #[case] pre_commit: bool,
        #[case] commit_msg: bool,
    ) {
        let (sandbox, repo) =
            repository("[tasks.every]\nrun = './record.sh'\ntags = 'hook:always'\n");
        sandbox.mh_ok(&repo, &["install"]);

        let mut command =
            sandbox.git_command(&repo, &["commit", "--quiet", "--allow-empty", "-m", "test"]);
        if let Some(value) = value {
            command.env("MH_HOOKS", value);
        }
        command.assert().success();

        let events = events(&repo);
        let ran = |name: &str| events.iter().any(|event| event == name);
        // A task without staged files to receive does not run on `pre-commit`.
        assert_eq!(ran("pre-commit"), false, "{events:?}");
        assert_eq!(ran("commit-msg"), commit_msg, "{events:?}");
        fs::write(repo.join("file.txt"), "second\n").unwrap();
        sandbox.git(&repo, &["add", "file.txt"]);
        let mut command = sandbox.git_command(&repo, &["commit", "--quiet", "-m", "test"]);
        if let Some(value) = value {
            command.env("MH_HOOKS", value);
        }
        command.assert().success();
        let events = super::events(&repo);
        assert_eq!(
            events.iter().any(|event| event.starts_with("pre-commit ")),
            pre_commit,
            "{events:?}"
        );
    }

    #[test]
    fn a_protected_branch_can_be_checked_out_with_a_task_that_always_runs() {
        let mh = env!("CARGO_BIN_EXE_mh");
        let config = format!(
            "[tasks.branch]\nrun = '\"{mh}\" check branch --branch main --branch master'\ntags = 'hook:always'\n"
        );
        let (sandbox, repo) = repository(&config);
        sandbox.mh_ok(&repo, &["install"]);
        sandbox.git(&repo, &["switch", "--quiet", "--create", "other"]);

        sandbox.git(&repo, &["switch", "--quiet", "-"]);
    }
}

/// The events whose hooks are in the configuration.
fn installed(sandbox: &Sandbox, repo: &Path) -> Vec<String> {
    let mut events: Vec<_> = sandbox
        .config(repo)
        .lines()
        .filter_map(|line| line.strip_prefix("hook.mise-hooks-"))
        .filter_map(|line| Some(line.split_once(".event=")?.0.to_owned()))
        .collect();
    events.sort();
    events
}

const CONFIGURED: &str = "
[tasks.lint]
run = 'true'
tags = ['hook:pre-commit', 'hook:pre-push']
[tasks.install]
run = 'true'
tags = 'hook:post-merge'
";

#[rstest]
#[case::every_task(&[], &["post-merge", "pre-commit", "pre-push"])]
#[case::one(&["pre-commit"], &["pre-commit"])]
#[case::several(&["pre-commit", "pre-push"], &["pre-commit", "pre-push"])]
#[case::without_task(&["pre-rebase"], &[])]
#[case::excluded(&["--exclude", "pre-push"], &["post-merge", "pre-commit"])]
#[case::several_excluded(&["--exclude", "pre-push", "post-merge"], &["pre-commit"])]
fn only_the_selected_events_with_tasks_are_installed(
    #[case] args: &[&str],
    #[case] expected: &[&str],
) {
    let (sandbox, repo) = repository(CONFIGURED);

    sandbox.mh_ok(&repo, &[&["install"], args].concat());

    assert_eq!(installed(&sandbox, &repo), expected);
}

#[test]
fn an_installation_removes_the_hooks_that_are_not_wanted_anymore() {
    let (sandbox, repo) = repository(CONFIGURED);
    sandbox.mh_ok(&repo, &["install"]);

    let output = sandbox.mh_ok(&repo, &["install", "pre-commit"]);

    assert!(output.contains("pre-push            removed"), "{output}");
    assert_eq!(installed(&sandbox, &repo), ["pre-commit"]);

    fs::write(repo.join("mise.toml"), "").unwrap();
    sandbox.mh_ok(&repo, &["install"]);
    assert!(installed(&sandbox, &repo).is_empty());
}

#[test]
fn a_task_that_always_runs_installs_every_event() {
    let (sandbox, repo) = repository("[tasks.every]\nrun = 'true'\ntags = 'hook:always'\n");

    sandbox.mh_ok(&repo, &["install"]);
    let config = sandbox.config(&repo);
    sandbox.mh_ok(&repo, &["install"]);
    assert_eq!(sandbox.config(&repo), config);
    assert_eq!(installed(&sandbox, &repo).len(), 11);

    sandbox.mh_ok(&repo, &["install", "--exclude", "post-checkout"]);
    let events = installed(&sandbox, &repo);
    assert_eq!(events.len(), 10);
    assert!(!events.contains(&"post-checkout".to_owned()));
}

#[test]
fn a_disabled_hook_stays_disabled_when_its_tasks_come_back() {
    let (sandbox, repo) = repository(CONFIGURED);
    sandbox.mh_ok(&repo, &["install"]);
    sandbox.git(
        &repo,
        &["config", "hook.mise-hooks-post-merge.enabled", "false"],
    );

    sandbox.mh_ok(&repo, &["install", "--exclude", "post-merge"]);
    // Git must accept what is left of the hook.
    sandbox.git(&repo, &["hook", "list", "pre-commit"]);
    assert_eq!(installed(&sandbox, &repo), ["pre-commit", "pre-push"]);
    let output = sandbox.mh_ok(&repo, &["install"]);

    assert!(output.contains("post-merge          disabled"), "{output}");
}

#[test]
fn an_unreadable_configuration_leaves_the_hooks_as_they_are() {
    let (sandbox, repo) = repository(CONFIGURED);
    sandbox.mh_ok(&repo, &["install"]);
    let config = sandbox.config(&repo);
    fs::write(repo.join("mise.toml"), "[tasks.x\n").unwrap();

    sandbox
        .mh(&repo, &["install"])
        .assert()
        .failure()
        .stderr(contains("mise_hooks::mise::failed"));

    assert_eq!(sandbox.config(&repo), config);
}

#[test]
fn the_list_shows_the_events_without_a_hook_once_installed() {
    let (sandbox, repo) = repository(CONFIGURED);
    let output = sandbox.mh_ok(&repo, &["list"]);
    assert!(!output.contains("no hook installed"), "{output}");
    sandbox.mh_ok(&repo, &["install", "pre-commit"]);

    let output = sandbox.mh_ok(&repo, &["list"]);

    assert!(output.contains("pre-commit\n"), "{output}");
    assert!(
        output.contains("pre-push  (no hook installed, run mh install)"),
        "{output}"
    );
}
