//! `mh list`, against real Mise projects.
//!
//! Failures that a real Mise cannot produce on demand use a stub, on Unix only:
//! Windows cannot run a script under the name `mise.exe`.

use std::fs;
use std::path::Path;

use assert_cmd::Command;
use predicates::prelude::*;
use predicates::str::{contains, is_empty};
use pretty_assertions::assert_eq;
use rstest::rstest;
use tempfile::TempDir;

const TASKS: &str = r#"
[tasks.build]
run = "true"

[tasks.lint]
run = "true"
sources = ["src/**/*.py"]
tags = ["hook:pre-commit", "hook:pre-push"]

[tasks.types]
run = "true"
hide = true
sources = ["src/**/*.py", "tests/**/*.py"]
tags = ["hook:pre-commit", "hook:files:all"]
"#;

/// A project with these files.
fn project(files: &[(&str, &str)]) -> TempDir {
    let dir = TempDir::new().unwrap();
    for (name, content) in files {
        fs::write(dir.path().join(name), content).unwrap();
    }
    dir
}

/// `mh` in `dir`, isolated from the configuration of the developer.
fn mh(dir: &Path) -> Command {
    let mut command = Command::cargo_bin("mh").unwrap();
    command
        .current_dir(dir)
        .env("MISE_TRUSTED_CONFIG_PATHS", dir)
        .env("MISE_GLOBAL_CONFIG_FILE", dir.join("global.toml"))
        .env("NO_COLOR", "1")
        .env_remove("MISE_ENV")
        .env_remove("FORCE_COLOR")
        .env_remove("CLICOLOR_FORCE")
        .env_remove("RUST_BACKTRACE");
    command
}

fn stdout(command: &mut Command) -> String {
    String::from_utf8(command.assert().success().get_output().stdout.clone()).unwrap()
}

#[rstest]
#[case::list("list")]
#[case::ls("ls")]
fn tasks_are_listed_by_event(#[case] name: &str) {
    let dir = project(&[("mise.toml", TASKS)]);

    assert_eq!(
        stdout(mh(dir.path()).arg(name)),
        "\
pre-commit
  lint   staged files  src/**/*.py
  types  all files     src/**/*.py, tests/**/*.py

pre-push
  lint  no files      src/**/*.py
"
    );
}

#[test]
fn the_types_of_a_task_are_listed() {
    let dir = project(&[(
        "mise.toml",
        r#"
[tasks.lint]
run = "true"
sources = ["src/**", "package.json"]
tags = ["hook:pre-commit", "hook:types:typescript", "hook:types:javascript"]

[tasks.spell]
run = "true"
tags = ["hook:pre-commit", "hook:types:markdown"]
"#,
    )]);

    assert_eq!(
        stdout(mh(dir.path()).arg("list")),
        "\
pre-commit
  lint   staged files  src/**, package.json  types: javascript, typescript
  spell  staged files  types: markdown
"
    );
}

#[test]
fn one_event_can_be_requested() {
    let dir = project(&[("mise.toml", TASKS)]);

    assert_eq!(
        stdout(mh(dir.path()).args(["list", "pre-push"])),
        "pre-push\n  lint  no files      src/**/*.py\n"
    );
}

#[test]
fn the_hooks_environment_is_active() {
    let dir = project(&[
        ("mise.toml", ""),
        (
            "mise.hooks.toml",
            "[tasks.message]\nrun = 'true'\ntags = 'hook:commit-msg'\n",
        ),
    ]);

    assert_eq!(
        stdout(mh(dir.path()).arg("list")),
        "commit-msg\n  message  no files\n"
    );
}

#[test]
fn an_environment_left_in_the_shell_is_ignored() {
    let dir = project(&[
        ("mise.toml", TASKS),
        (
            "mise.ci.toml",
            "[tasks.deploy]\nrun = 'true'\ntags = 'hook:pre-push'\n",
        ),
    ]);

    let mut command = mh(dir.path());
    command.args(["list", "pre-push"]).env("MISE_ENV", "ci");
    assert_eq!(
        stdout(&mut command),
        "pre-push\n  lint  no files      src/**/*.py\n"
    );
}

#[test]
fn global_tasks_are_excluded() {
    let dir = project(&[
        ("mise.toml", ""),
        (
            "global.toml",
            "[tasks.personal]\nrun = 'true'\ntags = 'hook:pre-commit'\n",
        ),
    ]);

    assert_eq!(stdout(mh(dir.path()).arg("list")), "");
}

#[rstest]
#[case::any_event(&["list"], "No task runs on a hook")]
#[case::one_event(&["list", "commit-msg"], "No task runs on commit-msg")]
fn a_project_without_matching_tasks_is_not_an_error(#[case] args: &[&str], #[case] message: &str) {
    let dir = project(&[("mise.toml", "[tasks.build]\nrun = 'true'\n")]);

    mh(dir.path())
        .args(args)
        .assert()
        .success()
        .stdout(is_empty())
        .stderr(contains(message));
}

#[test]
fn an_unknown_event_names_the_supported_ones() {
    let dir = project(&[]);

    mh(dir.path())
        .args(["list", "post-commit"])
        .assert()
        .failure()
        .stderr(contains("pre-commit, pre-merge-commit").and(contains("post-rewrite")));
}

#[test]
fn an_invalid_tag_names_its_task() {
    let dir = project(&[(
        "mise.toml",
        "[tasks.lint]\nrun = 'true'\ntags = 'hook:post-commit'\n",
    )]);

    mh(dir.path())
        .arg("list")
        .assert()
        .failure()
        .stdout(is_empty())
        .stderr(contains("mise_hooks::tags::unknown_event").and(contains("`lint`")));
}

#[test]
fn an_invalid_hooks_file_shows_the_message_from_mise() {
    let dir = project(&[("mise.toml", TASKS), ("mise.hooks.toml", "[tasks.x\n")]);

    mh(dir.path())
        .arg("list")
        .assert()
        .failure()
        .stderr(contains("mise_hooks::mise::failed").and(contains("TOML parse error")));
}

#[test]
fn a_missing_mise_is_reported() {
    let dir = project(&[]);

    mh(dir.path())
        .arg("list")
        .env("PATH", dir.path())
        .assert()
        .failure()
        .stderr(contains("mise_hooks::mise::not_found"));
}

#[cfg(unix)]
#[rstest]
#[case::without_the_flag(
    "echo \"error: unexpected argument '--no-global' found\" >&2; exit 2",
    "outdated"
)]
#[case::without_the_flag_in_color(
    r#"[ -n "$NO_COLOR" ] && [ -z "$CLICOLOR_FORCE" ] || style=$(printf '\033[33m')
echo "error: unexpected argument '$style--no-global' found" >&2; exit 2"#,
    "outdated"
)]
#[case::without_tags(r#"echo '[{"name": "lint", "sources": []}]'"#, "outdated")]
#[case::unreadable("echo oops", "output")]
#[case::failing("echo 'something broke' >&2; exit 1", "failed")]
fn an_unusable_mise_is_reported(#[case] script: &str, #[case] code: &str) {
    use std::os::unix::fs::PermissionsExt;

    let dir = project(&[("mise", &format!("#!/bin/sh\n{script}\n"))]);
    fs::set_permissions(dir.path().join("mise"), fs::Permissions::from_mode(0o755)).unwrap();

    mh(dir.path())
        .arg("list")
        .env("PATH", dir.path())
        .env("CLICOLOR_FORCE", "1")
        .assert()
        .failure()
        .stderr(contains(format!("mise_hooks::mise::{code}")));
}
