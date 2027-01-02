//! `mh install` and `mh uninstall`, against real Git repositories.

mod common;

use std::fs;
use std::path::PathBuf;

use predicates::prelude::*;
use predicates::str::contains;
use pretty_assertions::assert_eq;
use rstest::rstest;

use common::{Sandbox, TASKS, script};

/// What the task of `pre-commit` prints.
const HOOK_RAN: &str = "ran pre-commit";

const INSTALLED: &str = "\
Hooks for the whole repository:
  pre-commit          installed
  commit-msg          installed
  pre-push            installed
";

/// A repository whose tasks print the event they run for.
fn repository() -> (Sandbox, PathBuf) {
    let (sandbox, repo) = Sandbox::with_repository();
    fs::write(repo.join("mise.toml"), TASKS).unwrap();
    (sandbox, repo)
}

#[test]
fn installed_hooks_run_on_every_event() {
    let (sandbox, repo) = repository();

    assert_eq!(sandbox.mh_ok(&repo, &["install"]), INSTALLED);

    let commit = sandbox.commit(&repo);
    assert!(commit.contains(HOOK_RAN), "{commit}");
    assert!(commit.contains("ran commit-msg"), "{commit}");

    let remote = sandbox.path("remote.git");
    sandbox.git(
        &repo,
        &["init", "--quiet", "--bare", remote.to_str().unwrap()],
    );
    let push = sandbox
        .git_command(
            &repo,
            &["push", "--quiet", remote.to_str().unwrap(), "HEAD:main"],
        )
        .env("MH_VERBOSE", "1")
        .assert()
        .success();
    // Git leaves the output of this hook alone, unlike the others.
    let push = String::from_utf8(push.get_output().stdout.clone()).unwrap();
    assert!(push.contains("ran pre-push"), "{push}");
}

#[rstest]
#[case::unset(None, true, true)]
#[case::empty(Some(""), true, true)]
#[case::off(Some("off"), false, false)]
#[case::only(Some("only:commit-msg"), false, true)]
#[case::skip(Some("skip:commit-msg"), true, false)]
fn the_environment_selects_the_events_of_a_commit(
    #[case] value: Option<&str>,
    #[case] pre_commit: bool,
    #[case] commit_msg: bool,
) {
    let (sandbox, repo) = repository();
    sandbox.mh_ok(&repo, &["install"]);
    let config = sandbox.config(&repo);

    let mut commit = sandbox.git_command(&repo, &["commit", "--allow-empty", "-m", "test"]);
    commit.env("MH_VERBOSE", "1");
    if let Some(value) = value {
        commit.env("MH_HOOKS", value);
    }
    let assert = commit.assert().success();

    let output = String::from_utf8_lossy(&assert.get_output().stderr).into_owned();
    for (event, runs) in [("pre-commit", pre_commit), ("commit-msg", commit_msg)] {
        assert_eq!(output.contains(&format!("ran {event}")), runs, "{output}");
        // A check is never skipped in silence.
        let skipped = format!("{event} skipped by MH_HOOKS=");
        assert_eq!(output.contains(&skipped), !runs, "{output}");
    }
    assert_eq!(sandbox.config(&repo), config);
}

#[test]
fn an_invalid_selection_of_events_stops_the_commit() {
    let (sandbox, repo) = repository();
    sandbox.mh_ok(&repo, &["install"]);

    sandbox
        .git_command(&repo, &["commit", "--allow-empty", "-m", "test"])
        .env("MH_HOOKS", "skip:lint")
        .env("MH_VERBOSE", "1")
        .assert()
        .failure()
        .stderr(contains("mise_hooks::filter::invalid").and(contains(HOOK_RAN).not()));
}

#[test]
fn a_skipped_push_with_many_refs_succeeds() {
    let (sandbox, repo) = repository();
    sandbox.mh_ok(&repo, &["install"]);
    // More than a pipe holds: Git is still writing the refs when `mh`, which
    // does not read them, exits.
    let refs: String = (0..2000)
        .map(|index| format!("create refs/heads/a-long-name-for-a-branch-{index} HEAD\n"))
        .collect();
    sandbox
        .git_command(&repo, &["update-ref", "--stdin"])
        .write_stdin(refs)
        .assert()
        .success();
    let remote = sandbox.path("remote.git");
    let remote = remote.to_str().unwrap();
    sandbox.git(&repo, &["init", "--quiet", "--bare", remote]);

    sandbox
        .git_command(&repo, &["push", "--quiet", "--all", remote])
        .env("MH_HOOKS", "skip:pre-push")
        .env("MH_VERBOSE", "1")
        .assert()
        .success()
        .stdout(contains("ran pre-push").not())
        .stderr(contains("pre-push skipped by MH_HOOKS=skip:pre-push"));
}

#[test]
fn a_failing_task_stops_the_commit() {
    let (sandbox, repo) = Sandbox::with_repository();
    fs::write(
        repo.join("mise.toml"),
        "[tasks.lint]\nrun = 'exit 3'\ntags = ['hook:pre-commit', 'hook:files:none']\n",
    )
    .unwrap();
    sandbox.mh_ok(&repo, &["install"]);

    sandbox
        .git_command(&repo, &["commit", "--allow-empty", "-m", "test"])
        .assert()
        .failure();
}

#[test]
fn a_staged_file_reaches_its_task() {
    let (sandbox, repo) = Sandbox::with_repository();
    fs::write(
        repo.join("mise.toml"),
        "[tasks.lint]\nrun = 'echo checked'\nsources = ['src/*.txt']\ntags = 'hook:pre-commit'\n",
    )
    .unwrap();
    sandbox.mh_ok(&repo, &["install"]);
    fs::create_dir(repo.join("src")).unwrap();
    fs::write(repo.join("src/a.txt"), "a").unwrap();
    assert!(!sandbox.commit(&repo).contains("checked"));

    sandbox.git(&repo, &["add", "src"]);

    let commit = sandbox.commit(&repo);
    assert!(commit.contains("checked src/a.txt"), "{commit}");
}

#[test]
fn installing_twice_changes_nothing() {
    let (sandbox, repo) = repository();
    sandbox.mh_ok(&repo, &["install"]);
    let before = sandbox.config(&repo);

    let output = sandbox.mh_ok(&repo, &["install"]);

    assert_eq!(output.matches("already installed").count(), 3, "{output}");
    assert_eq!(sandbox.config(&repo), before);
    assert_eq!(sandbox.commit(&repo).matches(HOOK_RAN).count(), 1);
}

#[test]
fn an_earlier_installation_is_updated() {
    let (sandbox, repo) = repository();
    sandbox.mh_ok(&repo, &["install"]);
    let expected = sandbox.config(&repo);
    sandbox.git(
        &repo,
        &["config", "hook.mise-hooks-pre-commit.command", "false"],
    );

    let output = sandbox.mh_ok(&repo, &["install"]);

    assert!(output.contains("pre-commit          updated"), "{output}");
    assert_eq!(sandbox.config(&repo), expected);
}

#[test]
fn a_hook_disabled_by_the_user_stays_disabled() {
    let (sandbox, repo) = repository();
    sandbox.mh_ok(&repo, &["install"]);
    sandbox.git(
        &repo,
        &["config", "hook.mise-hooks-pre-commit.enabled", "false"],
    );

    let output = sandbox.mh_ok(&repo, &["install"]);

    assert!(output.contains("pre-commit          disabled"), "{output}");
    assert!(!sandbox.commit(&repo).contains(HOOK_RAN));
}

#[rstest]
#[case::default_directory(".git/hooks", None)]
#[case::hooks_path("my hooks", Some("my hooks"))]
fn existing_hooks_are_kept_and_still_run(
    #[case] directory: &str,
    #[case] hooks_path: Option<&str>,
) {
    let (sandbox, repo) = repository();
    if let Some(path) = hooks_path {
        sandbox.git(&repo, &["config", "core.hooksPath", path]);
    }
    let existing = repo.join(directory).join("pre-commit");
    script(&existing, "echo from the script >&2");
    sandbox.git(&repo, &["config", "hook.other.event", "pre-commit"]);
    sandbox.git(
        &repo,
        &["config", "hook.other.command", "echo from the other >&2"],
    );
    let config = sandbox.config(&repo);
    let content = fs::read_to_string(&existing).unwrap();

    let output = sandbox.mh_ok(&repo, &["install"]);
    assert!(
        output.contains("Also runs on pre-commit: other, the script in the hooks directory"),
        "{output}"
    );
    let commit = sandbox.commit(&repo);
    for expected in [HOOK_RAN, "from the script", "from the other"] {
        assert!(commit.contains(expected), "{commit}");
    }

    sandbox.mh_ok(&repo, &["uninstall"]);
    assert_eq!(sandbox.config(&repo), config);
    assert_eq!(fs::read_to_string(&existing).unwrap(), content);
    let commit = sandbox.commit(&repo);
    assert!(!commit.contains(HOOK_RAN), "{commit}");
    assert!(commit.contains("from the script"), "{commit}");
}

#[test]
fn uninstalling_twice_is_not_an_error() {
    let (sandbox, repo) = repository();
    sandbox.mh_ok(&repo, &["install"]);

    let first = sandbox.mh_ok(&repo, &["uninstall"]);
    let second = sandbox.mh_ok(&repo, &["uninstall"]);

    assert_eq!(first.matches("  removed").count(), 3, "{first}");
    assert!(second.contains("none installed"), "{second}");
}

/// A repository with a second worktree, and separate configurations or not.
fn with_worktrees(separate: bool) -> (Sandbox, PathBuf, PathBuf) {
    let (sandbox, repo) = repository();
    let linked = sandbox.path("linked");
    sandbox.git(
        &repo,
        &["worktree", "add", "--quiet", linked.to_str().unwrap()],
    );
    fs::write(linked.join("mise.toml"), TASKS).unwrap();
    if separate {
        sandbox.git(&repo, &["config", "extensions.worktreeConfig", "true"]);
    }
    (sandbox, repo, linked)
}

#[test]
fn separate_configurations_limit_the_hooks_to_the_worktree() {
    let (sandbox, repo, linked) = with_worktrees(true);

    let output = sandbox.mh_ok(&linked, &["install"]);

    assert!(output.starts_with("Hooks for this worktree:"), "{output}");
    assert!(sandbox.commit(&linked).contains(HOOK_RAN));
    assert!(!sandbox.commit(&repo).contains(HOOK_RAN));
}

#[rstest]
#[case::shared_configuration(false, &["install"])]
#[case::forced(true, &["install", "--repo"])]
fn the_repository_scope_covers_every_worktree(#[case] separate: bool, #[case] args: &[&str]) {
    let (sandbox, repo, linked) = with_worktrees(separate);

    assert_eq!(sandbox.mh_ok(&linked, args), INSTALLED);

    assert!(sandbox.commit(&linked).contains(HOOK_RAN));
    assert!(sandbox.commit(&repo).contains(HOOK_RAN));
}

#[test]
fn hooks_in_both_scopes_run_once_and_are_removed_one_scope_at_a_time() {
    let (sandbox, _, linked) = with_worktrees(true);
    sandbox.mh_ok(&linked, &["install", "--repo"]);
    sandbox.mh_ok(&linked, &["install"]);
    assert_eq!(sandbox.commit(&linked).matches(HOOK_RAN).count(), 1);

    let output = sandbox.mh_ok(&linked, &["uninstall"]);
    assert!(output.contains("mh uninstall --repo"), "{output}");
    assert!(sandbox.commit(&linked).contains(HOOK_RAN));

    sandbox.mh_ok(&linked, &["uninstall", "--repo"]);
    assert!(!sandbox.commit(&linked).contains(HOOK_RAN));
}

#[test]
fn a_bare_repository_installs_for_its_worktrees() {
    let (sandbox, repo) = repository();
    let bare = sandbox.path("bare.git");
    sandbox.git(
        &repo,
        &["clone", "--quiet", "--bare", ".", bare.to_str().unwrap()],
    );
    sandbox.git(&bare, &["config", "extensions.worktreeConfig", "true"]);
    let linked = sandbox.path("linked");
    sandbox.git(
        &bare,
        &["worktree", "add", "--quiet", linked.to_str().unwrap()],
    );
    fs::write(linked.join("mise.toml"), TASKS).unwrap();

    // `core.bare` is shared here, and would make the worktree look bare.
    sandbox.git(&bare, &["config", "--worktree", "core.bare", "true"]);
    sandbox.git(&bare, &["config", "--local", "--unset", "core.bare"]);
    // There are no files to read the tasks from.
    sandbox
        .mh(&bare, &["install", "--repo"])
        .assert()
        .failure()
        .stderr(contains("mise_hooks::install::no_worktree"));
    assert_eq!(sandbox.mh_ok(&linked, &["install", "--repo"]), INSTALLED);

    assert!(sandbox.commit(&linked).contains(HOOK_RAN));
}

#[rstest]
#[case::install("install")]
#[case::uninstall("uninstall")]
fn a_directory_without_repository_is_an_error(#[case] name: &str) {
    let sandbox = Sandbox::new();

    sandbox
        .mh(sandbox.root(), &[name])
        // Otherwise a repository above the temporary directory would be found.
        .env("GIT_CEILING_DIRECTORIES", sandbox.root().parent().unwrap())
        .assert()
        .failure()
        .stderr(contains("mise_hooks::git::not_a_repository"));
}

#[test]
fn a_missing_git_is_reported() {
    let sandbox = Sandbox::new();

    sandbox
        .mh(sandbox.root(), &["install"])
        .env("PATH", sandbox.root())
        .assert()
        .failure()
        .stderr(contains("mise_hooks::git::not_found"));
}

// A stub, which Windows cannot run under the name `git.exe`.
#[cfg(unix)]
#[test]
fn a_git_that_ignores_configured_hooks_is_refused() {
    let sandbox = Sandbox::new();
    script(&sandbox.path("git"), "echo 'git version 2.53.0'");

    sandbox
        .mh(sandbox.root(), &["install"])
        .env("PATH", sandbox.root())
        .assert()
        .failure()
        .stderr(
            contains("mise_hooks::git::outdated")
                .and(contains("2.53.0"))
                .and(contains("2.54")),
        );
}
