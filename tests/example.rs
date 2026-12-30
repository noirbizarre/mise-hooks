//! The project in `examples/python`, from installation to removal, with its
//! real tools.
//!
//! Ignored by default because Mise downloads Python and Ruff. Run it with
//! `mise run example`.

mod common;

use std::fs;
use std::path::Path;

use predicates::prelude::*;
use predicates::str::contains;
use pretty_assertions::assert_eq;

use common::Sandbox;

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        // Left by a local run of the example, and ignored by Git.
        if entry.file_name() == "__pycache__" || entry.file_name() == ".ruff_cache" {
            continue;
        }
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

#[test]
#[ignore = "downloads tools: run it with `mise run example`"]
fn the_python_example_works_from_installation_to_removal() {
    let (sandbox, repo) = Sandbox::with_repository();
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/python");
    copy(&example, &repo);
    let commit = ["commit", "--quiet", "-m", "test"];
    let source = repo.join("src/greeting.py");

    assert_eq!(
        sandbox.mh_ok(&repo, &["list"]),
        "\
pre-commit
  format  staged files  src/**/*.py, tests/**/*.py
  lint    staged files  src/**/*.py, tests/**/*.py

pre-push
  tests  no files      src/**/*.py, tests/**/*.py
"
    );
    sandbox.mh_ok(&repo, &["install"]);

    // The project as published passes its own checks.
    sandbox.git(&repo, &["add", "."]);
    sandbox.git(&repo, &commit);

    // The commands of `docs/ci.md`, which run without mh and without files.
    let ci = || {
        sandbox
            .mise(
                &repo,
                &[
                    "--env",
                    "hooks",
                    "run",
                    "--continue-on-error",
                    "--tag",
                    "hook:pre-commit",
                ],
            )
            .assert()
    };
    let diff = || {
        sandbox
            .git_command(&repo, &["diff", "--exit-code", "--quiet"])
            .assert()
    };
    ci().success();
    diff().success();

    let correct = fs::read_to_string(&source).unwrap();
    fs::write(&source, format!("import os\n\n\n{correct}")).unwrap();
    sandbox.git(&repo, &["add", "."]);
    sandbox
        .git_command(&repo, &commit)
        .assert()
        .failure()
        .stderr(contains("F401"));
    ci().failure();
    diff().success();

    fs::write(&source, correct.replace("(name)", "( name )")).unwrap();
    sandbox.git(&repo, &["add", "."]);
    // The formatter succeeds, so only the comparison finds the problem.
    ci().success();
    diff().failure();
    sandbox.git(&repo, &["checkout", "--quiet", "."]);

    sandbox
        .git_command(&repo, &commit)
        .assert()
        .failure()
        .stderr(contains("staged_files_modified").and(contains("src/greeting.py")));
    assert_eq!(fs::read_to_string(&source).unwrap(), correct);

    let remote = sandbox.path("remote.git");
    let remote = remote.to_str().unwrap();
    sandbox.git(&repo, &["init", "--quiet", "--bare", remote]);
    sandbox.git(&repo, &["push", "--quiet", remote, "HEAD:main"]);

    fs::write(&source, correct.replace("Hello", "Goodbye")).unwrap();
    sandbox.git(&repo, &["add", "."]);
    // The tests only run on a push, so the commit itself is accepted.
    sandbox.git(&repo, &commit);
    sandbox
        .git_command(&repo, &["push", "--quiet", remote, "HEAD:main"])
        .assert()
        .failure()
        .stderr(contains("AssertionError"));

    sandbox.mh_ok(&repo, &["uninstall"]);
    sandbox.git(&repo, &["push", "--quiet", remote, "HEAD:main"]);
}
