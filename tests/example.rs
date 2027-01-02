//! The projects in `examples`, from installation to removal, with their real
//! tools.
//!
//! Ignored by default because Mise downloads the tools. Run them with
//! `mise run example`.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use predicates::prelude::*;
use predicates::str::contains;
use pretty_assertions::assert_eq;

use common::Sandbox;

/// Left by a local run of an example, and ignored by Git.
const GENERATED: [&str; 5] = [
    "__pycache__",
    ".pytest_cache",
    ".ruff_cache",
    ".venv",
    "target",
];

const COMMIT: [&str; 4] = ["commit", "--quiet", "-m", "test"];

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        if GENERATED.iter().any(|name| entry.file_name() == *name) {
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

/// What differs between the examples.
struct Example {
    name: &'static str,
    /// The output of `mh list`.
    list: &'static str,
    source: &'static str,
    /// A replacement in `source` that the linter refuses, and its message.
    lint: (&'static str, &'static str, &'static str),
    /// A replacement in `source` that only the formatter corrects.
    format: (&'static str, &'static str),
    /// What the tests write when the greeting changes.
    test_failure: &'static str,
}

impl Example {
    /// Install the hooks, commit, push and remove the hooks.
    fn check(&self) {
        let (sandbox, repo) = Sandbox::with_repository();
        let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
        copy(&example.join(self.name), &repo);

        assert_eq!(sandbox.mh_ok(&repo, &["list"]), self.list);
        sandbox.mh_ok(&repo, &["install"]);

        // The project as published passes its own checks.
        sandbox.git(&repo, &["add", "."]);
        sandbox.git(&repo, &COMMIT);

        self.check_commits(&sandbox, &repo);
        self.check_pushes(&sandbox, &repo);
    }

    fn replace(&self, repo: &Path, (from, to): (&str, &str)) -> PathBuf {
        let source = repo.join(self.source);
        let content = fs::read_to_string(&source).unwrap();
        assert!(content.contains(from), "{from} is not in {content}");
        fs::write(&source, content.replacen(from, to, 1)).unwrap();
        source
    }

    fn check_commits(&self, sandbox: &Sandbox, repo: &Path) {
        // The commands of `docs/ci.md`, which run without mh and without files.
        let ci = || {
            sandbox
                .mise(
                    repo,
                    &["run", "--continue-on-error", "--tag", "hook:pre-commit"],
                )
                .assert()
        };
        let diff = || {
            sandbox
                .git_command(repo, &["diff", "--exit-code", "--quiet"])
                .assert()
        };
        ci().success();
        diff().success();

        let source = repo.join(self.source);
        let correct = fs::read_to_string(&source).unwrap();

        let (from, to, message) = self.lint;
        self.replace(repo, (from, to));
        sandbox.git(repo, &["add", "."]);
        sandbox
            .git_command(repo, &COMMIT)
            .assert()
            .failure()
            .stderr(contains(message));
        ci().failure();
        diff().success();

        fs::write(&source, &correct).unwrap();
        self.replace(repo, self.format);
        sandbox.git(repo, &["add", "."]);
        // The formatter succeeds, so only the comparison finds the problem.
        ci().success();
        diff().failure();
        sandbox.git(repo, &["checkout", "--quiet", "."]);

        sandbox
            .git_command(repo, &COMMIT)
            .assert()
            .failure()
            .stderr(contains("staged_files_modified").and(contains(self.source)));
        assert_eq!(fs::read_to_string(&source).unwrap(), correct);
    }

    fn check_pushes(&self, sandbox: &Sandbox, repo: &Path) {
        let remote = sandbox.path("remote.git");
        let remote = remote.to_str().unwrap();
        let push = ["push", "--quiet", remote, "HEAD:main"];
        sandbox.git(repo, &["init", "--quiet", "--bare", remote]);
        sandbox.git(repo, &push);

        self.replace(repo, ("Hello", "Goodbye"));
        sandbox.git(repo, &["add", "."]);
        // The tests only run on a push, so the commit itself is accepted.
        sandbox.git(repo, &COMMIT);
        let refused = sandbox.git_command(repo, &push).assert().failure();
        let output = refused.get_output();
        // Cargo writes the failures on the standard output, unlike pytest.
        let output = [output.stdout.as_slice(), output.stderr.as_slice()].concat();
        let output = String::from_utf8_lossy(&output);
        assert!(output.contains(self.test_failure), "{output}");

        sandbox.mh_ok(repo, &["uninstall"]);
        sandbox.git(repo, &push);
    }
}

#[test]
#[ignore = "downloads tools: run it with `mise run example`"]
fn the_python_example_works_from_installation_to_removal() {
    Example {
        name: "python",
        list: "\
pre-commit
  format  staged files  src/**/*.py, tests/**/*.py
  lint    staged files  src/**/*.py, tests/**/*.py
  types   no files      src/**/*.py, tests/**/*.py, pyproject.toml, uv.lock

pre-push
  tests  no files      src/**/*.py, tests/**/*.py, pyproject.toml, uv.lock
",
        source: "src/greeting.py",
        lint: ("def greet", "import os\n\n\ndef greet", "F401"),
        format: ("(name: str)", "( name: str )"),
        test_failure: "AssertionError",
    }
    .check();
}

#[test]
#[ignore = "downloads tools: run it with `mise run example`"]
fn the_rust_example_works_from_installation_to_removal() {
    Example {
        name: "rust",
        list: "\
pre-commit
  format  no files      **/*.rs
  lint    no files      **/*.rs, Cargo.toml, Cargo.lock

pre-push
  tests  no files      **/*.rs, Cargo.toml, Cargo.lock
",
        source: "src/lib.rs",
        // The change that the README of the example suggests.
        lint: (
            "    format!",
            "    let _ = name.clone();\n    format!",
            "noop_method_call",
        ),
        format: ("(name: &str)", "( name: &str )"),
        test_failure: "the_name_is_in_the_greeting",
    }
    .check();
}
