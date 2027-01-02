//! The tasks of the projects of a Mise monorepo.
//!
//! On Unix only, for the shell commands of the tasks.
#![cfg(unix)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use pretty_assertions::assert_eq;
use rstest::rstest;

use common::Sandbox;

/// A task that writes its directory, a variable and its files to `ran.log`, at
/// the root of the repository.
fn recorder(name: &str, fields: &str) -> String {
    format!(
        r#"
[tasks.{name}]
run = '''
#!/bin/sh
echo "{name} in ${{PWD##*/}} with $LEVEL: $*" >> "$(git rev-parse --show-toplevel)/ran.log"
'''
{fields}
"#
    )
}

const PRE_COMMIT: &str = "tags = ['hook:pre-commit']";

/// A monorepo with a task named `lint` at the root and in two projects.
fn monorepo() -> (Sandbox, PathBuf) {
    let (sandbox, repo) = Sandbox::with_repository();
    let root = "monorepo_root = true\n\
        [monorepo]\n\
        config_roots = ['services/*']\n\
        [env]\n\
        LEVEL = 'root'\n";
    let lint = |sources: &str| recorder("lint", &format!("sources = ['{sources}']\n{PRE_COMMIT}"));
    write(&repo, "mise.toml", &format!("{root}{}", lint("*.md")));
    for project in ["api", "worker"] {
        let config = format!("services/{project}/mise.toml");
        write(&repo, &config, &lint("**/*.py"));
    }
    write(
        &repo,
        "services/api/mise.hooks.toml",
        "[env]\nLEVEL = 'api'\n",
    );
    (sandbox, repo)
}

fn write(repo: &Path, file: &str, content: &str) {
    let path = repo.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn append(repo: &Path, file: &str, content: &str) {
    let current = fs::read_to_string(repo.join(file)).unwrap();
    write(repo, file, &format!("{current}{content}"));
}

fn stage(sandbox: &Sandbox, repo: &Path, files: &[&str]) {
    for file in files {
        write(repo, file, file);
        sandbox.git(repo, &["add", file]);
    }
}

/// What the recorders wrote, sorted because Mise runs them in parallel.
fn ran(repo: &Path) -> Vec<String> {
    let log = fs::read_to_string(repo.join("ran.log")).unwrap_or_default();
    let mut lines: Vec<_> = log.lines().map(ToOwned::to_owned).collect();
    lines.sort();
    lines
}

#[rstest]
#[case::root(&["a.md"], &["lint in repo with root: a.md"])]
#[case::one_project(
    &["services/api/src/a.py"],
    &["lint in api with api: src/a.py"],
)]
#[case::every_project(
    &["a.md", "services/api/a.py", "services/worker/b.py"],
    &[
        "lint in api with api: a.py",
        "lint in repo with root: a.md",
        "lint in worker with root: b.py",
    ],
)]
#[case::outside_of_the_projects(&["other/a.py"], &[])]
fn a_commit_runs_the_tasks_of_the_projects_it_changes(
    #[case] files: &[&str],
    #[case] expected: &[&str],
) {
    let (sandbox, repo) = monorepo();
    sandbox.mh_ok(&repo, &["install"]);
    stage(&sandbox, &repo, files);

    sandbox.commit(&repo);

    assert_eq!(ran(&repo), expected);
}

#[test]
fn a_file_can_concern_the_root_and_a_project() {
    let (sandbox, repo) = monorepo();
    let fields = format!("sources = ['**/*.py']\n{PRE_COMMIT}");
    append(&repo, "mise.toml", &recorder("spell", &fields));
    stage(&sandbox, &repo, &["services/api/a.py"]);

    sandbox.mh_ok(&repo, &["pre-commit"]);

    assert_eq!(
        ran(&repo),
        [
            "lint in api with api: a.py",
            "spell in repo with root: services/api/a.py",
        ]
    );
}

#[test]
fn a_failure_in_a_project_stops_the_commit() {
    let (sandbox, repo) = monorepo();
    write(
        &repo,
        "services/worker/mise.toml",
        "[tasks.lint]\nrun = 'echo broken; exit 1'\ntags = ['hook:pre-commit']\n",
    );
    stage(&sandbox, &repo, &["services/worker/a.py"]);

    let assert = sandbox.mh(&repo, &["pre-commit"]).assert().code(1);

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    assert!(stdout.contains("//services/worker:lint"), "{stdout}");
    assert!(stdout.contains("broken"), "{stdout}");
}

#[test]
fn the_hooks_of_an_event_that_only_a_project_uses_are_installed() {
    let (sandbox, repo) = monorepo();
    let push = recorder("tests", "tags = ['hook:pre-push']");
    append(&repo, "services/api/mise.toml", &push);

    sandbox.mh_ok(&repo, &["install"]);

    let config = sandbox.config(&repo);
    assert!(config.contains("hook.mise-hooks-pre-push."), "{config}");
}

#[rstest]
#[case::root("")]
#[case::project("services/api")]
fn the_tasks_of_all_the_projects_are_listed(#[case] dir: &str) {
    let (sandbox, repo) = monorepo();

    let output = sandbox.mh_ok(&repo.join(dir), &["list"]);

    for name in ["//:lint", "//services/api:lint", "//services/worker:lint"] {
        assert!(output.contains(name), "{output}");
    }
}

#[rstest]
#[case::name("ask")]
#[case::name_in_the_project(":ask")]
#[case::full_name("//services/api:ask")]
fn a_dependency_that_asks_a_question_keeps_the_terminal(#[case] dependency: &str) {
    let (sandbox, repo) = monorepo();
    let config = format!(
        "[tasks.lint]\nrun = 'true'\ndepends = '{dependency}'\ntags = ['hook:pre-commit']\n\
        [tasks.ask]\nrun = 'echo question'\ninteractive = true\n"
    );
    write(&repo, "services/api/mise.toml", &config);
    stage(&sandbox, &repo, &["services/api/a.py"]);

    let output = sandbox.mh_ok(&repo, &["pre-commit"]);

    assert!(output.contains("question\n"), "{output}");
}

#[test]
fn without_a_monorepo_root_only_the_tasks_of_the_root_run() {
    let (sandbox, repo) = monorepo();
    let fields = format!("sources = ['*.md']\n{PRE_COMMIT}");
    write(&repo, "mise.toml", &recorder("lint", &fields));
    stage(&sandbox, &repo, &["a.md", "services/api/a.py"]);

    sandbox.mh_ok(&repo, &["pre-commit"]);

    assert_eq!(ran(&repo), ["lint in repo with : a.md"]);
}
