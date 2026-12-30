//! `mh install` and `mh uninstall`, against real Git repositories.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use predicates::prelude::*;
use predicates::str::contains;
use pretty_assertions::assert_eq;
use rstest::rstest;
use tempfile::TempDir;

/// What an installed hook prints until it runs tasks.
const HOOK_RAN: &str = "mh does not run the tasks of pre-commit yet.";

const INSTALLED: &str = "\
Hooks for the whole repository:
  pre-commit  installed
  commit-msg  installed
  pre-push    installed
";

/// A temporary directory whose name has a space and a quote, because both are
/// special to the shell that runs hooks.
struct Sandbox(TempDir);

impl Sandbox {
    fn new() -> Self {
        Self(TempDir::with_prefix("it's a repo ").unwrap())
    }

    /// A sandbox with a repository that has one commit.
    fn with_repository() -> (Self, PathBuf) {
        let sandbox = Self::new();
        let repo = sandbox.path("repo");
        fs::create_dir(&repo).unwrap();
        sandbox.git(&repo, &["init", "--quiet"]);
        sandbox.git(&repo, &["commit", "--quiet", "--allow-empty", "-m", "init"]);
        (sandbox, repo)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    /// Isolate `command` from the developer's configuration, and from the
    /// repository of a Git hook that would be running these tests.
    fn isolate(&self, command: &mut Command, dir: &Path) {
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with("GIT_") {
                command.env_remove(name);
            }
        }
        command
            .current_dir(dir)
            .env("GIT_CONFIG_GLOBAL", self.path("gitconfig"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .env("NO_COLOR", "1")
            .env_remove("FORCE_COLOR")
            .env_remove("CLICOLOR_FORCE");
    }

    fn mh(&self, dir: &Path, args: &[&str]) -> Command {
        let mut command = Command::cargo_bin("mh").unwrap();
        self.isolate(&mut command, dir);
        command.args(args);
        command
    }

    /// Run `mh`, which has to succeed, and return its output.
    fn mh_ok(&self, dir: &Path, args: &[&str]) -> String {
        let assert = self.mh(dir, args).assert().success();
        String::from_utf8(assert.get_output().stdout.clone()).unwrap()
    }

    /// Run `git`, which has to succeed.
    fn git(&self, dir: &Path, args: &[&str]) -> Output {
        let mut command = Command::new("git");
        self.isolate(&mut command, dir);
        command.args(args).assert().success().get_output().clone()
    }

    /// Commit, and return what the hooks wrote.
    fn commit(&self, dir: &Path) -> String {
        let output = self.git(dir, &["commit", "--quiet", "--allow-empty", "-m", "test"]);
        String::from_utf8(output.stderr).unwrap()
    }

    fn config(&self, dir: &Path) -> String {
        let output = self.git(dir, &["config", "--local", "--list"]);
        String::from_utf8(output.stdout).unwrap()
    }
}

fn script(path: &Path, content: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, format!("#!/bin/sh\n{content}\n")).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }
}

#[test]
fn installed_hooks_run_on_every_event() {
    let (sandbox, repo) = Sandbox::with_repository();

    assert_eq!(sandbox.mh_ok(&repo, &["install"]), INSTALLED);

    let commit = sandbox.commit(&repo);
    assert!(commit.contains(HOOK_RAN), "{commit}");
    assert!(commit.contains("tasks of commit-msg"), "{commit}");

    let remote = sandbox.path("remote.git");
    sandbox.git(
        &repo,
        &["init", "--quiet", "--bare", remote.to_str().unwrap()],
    );
    let push = sandbox.git(
        &repo,
        &["push", "--quiet", remote.to_str().unwrap(), "HEAD:main"],
    );
    let push = String::from_utf8(push.stderr).unwrap();
    assert!(push.contains("tasks of pre-push"), "{push}");
}

#[test]
fn installing_twice_changes_nothing() {
    let (sandbox, repo) = Sandbox::with_repository();
    sandbox.mh_ok(&repo, &["install"]);
    let before = sandbox.config(&repo);

    let output = sandbox.mh_ok(&repo, &["install"]);

    assert_eq!(output.matches("already installed").count(), 3, "{output}");
    assert_eq!(sandbox.config(&repo), before);
    assert_eq!(sandbox.commit(&repo).matches(HOOK_RAN).count(), 1);
}

#[test]
fn an_earlier_installation_is_updated() {
    let (sandbox, repo) = Sandbox::with_repository();
    sandbox.mh_ok(&repo, &["install"]);
    let expected = sandbox.config(&repo);
    sandbox.git(
        &repo,
        &["config", "hook.mise-hooks-pre-commit.command", "false"],
    );

    let output = sandbox.mh_ok(&repo, &["install"]);

    assert!(output.contains("pre-commit  updated"), "{output}");
    assert_eq!(sandbox.config(&repo), expected);
}

#[test]
fn a_hook_disabled_by_the_user_stays_disabled() {
    let (sandbox, repo) = Sandbox::with_repository();
    sandbox.mh_ok(&repo, &["install"]);
    sandbox.git(
        &repo,
        &["config", "hook.mise-hooks-pre-commit.enabled", "false"],
    );

    let output = sandbox.mh_ok(&repo, &["install"]);

    assert!(output.contains("pre-commit  disabled"), "{output}");
    assert!(!sandbox.commit(&repo).contains(HOOK_RAN));
}

#[rstest]
#[case::default_directory(".git/hooks", None)]
#[case::hooks_path("my hooks", Some("my hooks"))]
fn existing_hooks_are_kept_and_still_run(
    #[case] directory: &str,
    #[case] hooks_path: Option<&str>,
) {
    let (sandbox, repo) = Sandbox::with_repository();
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
    let (sandbox, repo) = Sandbox::with_repository();
    sandbox.mh_ok(&repo, &["install"]);

    let first = sandbox.mh_ok(&repo, &["uninstall"]);
    let second = sandbox.mh_ok(&repo, &["uninstall"]);

    assert_eq!(first.matches("  removed").count(), 3, "{first}");
    assert_eq!(second.matches("  not installed").count(), 3, "{second}");
}

/// A repository with a second worktree, and separate configurations or not.
fn with_worktrees(separate: bool) -> (Sandbox, PathBuf, PathBuf) {
    let (sandbox, repo) = Sandbox::with_repository();
    let linked = sandbox.path("linked");
    sandbox.git(
        &repo,
        &["worktree", "add", "--quiet", linked.to_str().unwrap()],
    );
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
    let (sandbox, repo) = Sandbox::with_repository();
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

    assert_eq!(sandbox.mh_ok(&bare, &["install"]), INSTALLED);

    // `core.bare` is shared here, and would make the worktree look bare.
    sandbox.git(&bare, &["config", "--worktree", "core.bare", "true"]);
    sandbox.git(&bare, &["config", "--local", "--unset", "core.bare"]);
    assert!(sandbox.commit(&linked).contains(HOOK_RAN));
}

#[rstest]
#[case::install("install")]
#[case::uninstall("uninstall")]
fn a_directory_without_repository_is_an_error(#[case] name: &str) {
    let sandbox = Sandbox::new();

    sandbox
        .mh(sandbox.0.path(), &[name])
        // Otherwise a repository above the temporary directory would be found.
        .env(
            "GIT_CEILING_DIRECTORIES",
            sandbox.0.path().parent().unwrap(),
        )
        .assert()
        .failure()
        .stderr(contains("mise_hooks::git::not_a_repository"));
}

#[test]
fn a_missing_git_is_reported() {
    let sandbox = Sandbox::new();

    sandbox
        .mh(sandbox.0.path(), &["install"])
        .env("PATH", sandbox.0.path())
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
        .mh(sandbox.0.path(), &["install"])
        .env("PATH", sandbox.0.path())
        .assert()
        .failure()
        .stderr(
            contains("mise_hooks::git::outdated")
                .and(contains("2.53.0"))
                .and(contains("2.54")),
        );
}
