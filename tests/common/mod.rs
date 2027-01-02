//! Real Git repositories to run `mh` in.

// Each test binary compiles this module and uses its own part of it.
#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use tempfile::TempDir;

/// A task per event, which prints the event it runs for.
pub const TASKS: &str = r#"
[tasks.commit]
run = "echo ran $MH_EVENT"
run_windows = "echo ran %MH_EVENT%"
tags = ["hook:pre-commit", "hook:files:none"]

[tasks.message]
run = "echo ran $MH_EVENT"
run_windows = "echo ran %MH_EVENT%"
tags = ["hook:commit-msg"]

[tasks.push]
run = "echo ran $MH_EVENT"
run_windows = "echo ran %MH_EVENT%"
tags = ["hook:pre-push"]
"#;

/// A temporary directory whose name has a space and a quote, because both are
/// special to the shell that runs hooks.
pub struct Sandbox(TempDir);

impl Sandbox {
    pub fn new() -> Self {
        Self(TempDir::with_prefix("it's a repo ").unwrap())
    }

    /// A sandbox with a repository that has one commit.
    pub fn with_repository() -> (Self, PathBuf) {
        let sandbox = Self::new();
        let repo = sandbox.path("repo");
        fs::create_dir(&repo).unwrap();
        sandbox.git(&repo, &["init", "--quiet"]);
        sandbox.git(&repo, &["commit", "--quiet", "--allow-empty", "-m", "init"]);
        (sandbox, repo)
    }

    /// The directory that holds everything.
    pub fn root(&self) -> &Path {
        self.0.path()
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    /// Isolate `command` from the developer's configuration, and from the
    /// repository of a Git hook that would be running these tests.
    pub fn isolate(&self, command: &mut Command, dir: &Path) {
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with("GIT_") {
                command.env_remove(name);
            }
        }
        command
            .current_dir(dir)
            .env("GIT_CONFIG_GLOBAL", self.path("gitconfig"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("MISE_TRUSTED_CONFIG_PATHS", self.0.path())
            .env("MISE_GLOBAL_CONFIG_FILE", self.path("global.toml"))
            // Mise keeps the output of each task there.
            .env("MISE_STATE_DIR", self.path("state"))
            .env_remove("MISE_ENV")
            .env_remove("MH_HOOKS")
            .env_remove("MH_VERBOSE")
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .env("NO_COLOR", "1")
            .env_remove("FORCE_COLOR")
            .env_remove("CLICOLOR_FORCE");
    }

    pub fn mh(&self, dir: &Path, args: &[&str]) -> Command {
        let mut command = Command::cargo_bin("mh").unwrap();
        self.isolate(&mut command, dir);
        command.args(args);
        command
    }

    /// Run `mh`, which has to succeed, and return its output.
    pub fn mh_ok(&self, dir: &Path, args: &[&str]) -> String {
        let assert = self.mh(dir, args).assert().success();
        String::from_utf8(assert.get_output().stdout.clone()).unwrap()
    }

    pub fn git_command(&self, dir: &Path, args: &[&str]) -> Command {
        let mut command = Command::new("git");
        self.isolate(&mut command, dir);
        command.args(args);
        command
    }

    pub fn mise(&self, dir: &Path, args: &[&str]) -> Command {
        let mut command = Command::new("mise");
        self.isolate(&mut command, dir);
        command.args(args);
        command
    }

    /// Run `git`, which has to succeed.
    pub fn git(&self, dir: &Path, args: &[&str]) -> Output {
        let assert = self.git_command(dir, args).assert().success();
        assert.get_output().clone()
    }

    /// Commit, and return what the hooks and their tasks wrote.
    pub fn commit(&self, dir: &Path) -> String {
        let args = ["commit", "--quiet", "--allow-empty", "-m", "test"];
        let mut command = self.git_command(dir, &args);
        let assert = command.env("MH_VERBOSE", "1").assert().success();
        String::from_utf8(assert.get_output().stderr.clone()).unwrap()
    }

    pub fn config(&self, dir: &Path) -> String {
        let output = self.git(dir, &["config", "--local", "--list"]);
        String::from_utf8(output.stdout).unwrap()
    }
}

/// `command` as one of the standard library, which can run in the background.
pub fn std_command(command: &Command) -> std::process::Command {
    let mut copy = std::process::Command::new(command.get_program());
    copy.args(command.get_args());
    if let Some(dir) = command.get_current_dir() {
        copy.current_dir(dir);
    }
    for (name, value) in command.get_envs() {
        match value {
            Some(value) => copy.env(name, value),
            None => copy.env_remove(name),
        };
    }
    copy
}

pub fn script(path: &Path, content: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, format!("#!/bin/sh\n{content}\n")).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }
}
