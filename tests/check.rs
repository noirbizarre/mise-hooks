//! `mh check`: the usual checks, by hand, in CI and on a commit.

mod common;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use predicates::prelude::*;
use predicates::str::{contains, is_empty};
use rstest::rstest;

use common::Sandbox;

const CONFLICT: &str = "<<<<<<< HEAD\na\n=======\nb\n>>>>>>> other\n";

/// Write a file and stage it.
fn add(sandbox: &Sandbox, repo: &Path, file: &str, content: impl AsRef<[u8]>) {
    let path = repo.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
    sandbox.git(repo, &["add", "--", file]);
}

/// The search path of the tasks, which find `mh` like any other tool.
fn path_with_mh() -> std::ffi::OsString {
    let mh = PathBuf::from(env!("CARGO_BIN_EXE_mh"));
    let mut path = vec![mh.parent().unwrap().to_owned()];
    path.extend(env::split_paths(&env::var_os("PATH").unwrap()));
    env::join_paths(path).unwrap()
}

/// Install the hooks of a project with one task for this check.
fn install(sandbox: &Sandbox, repo: &Path, command: &str, extra: &str) {
    fs::write(
        repo.join("mise.toml"),
        format!("[tasks.check]\nrun = '{command}'\n{extra}\n"),
    )
    .unwrap();
    sandbox.mh_ok(repo, &["install"]);
}

#[test]
fn without_files_all_the_tracked_ones_are_checked() {
    let (sandbox, repo) = Sandbox::with_repository();
    add(&sandbox, &repo, "src/a.txt", CONFLICT);
    add(&sandbox, &repo, "b.txt", CONFLICT);
    fs::write(repo.join("untracked.txt"), CONFLICT).unwrap();

    sandbox
        .mh(&repo, &["check", "conflicts"])
        .assert()
        .code(1)
        .stdout(
            contains("src/a.txt:1: ")
                .and(contains("b.txt:5: "))
                .and(contains("untracked").not()),
        )
        .stderr(contains("mise_hooks::check::conflicts"));
}

#[test]
fn only_the_files_received_are_checked() {
    let (sandbox, repo) = Sandbox::with_repository();
    add(&sandbox, &repo, "a.txt", CONFLICT);
    add(&sandbox, &repo, "[b].txt", "fine\n");
    // What `[b].txt` would select if it were a pattern.
    add(&sandbox, &repo, "b.txt", CONFLICT);

    sandbox
        .mh(&repo, &["check", "conflicts", "./[b].txt"])
        .assert()
        .success()
        .stdout(is_empty());
}

#[test]
fn a_subdirectory_only_contains_its_own_files() {
    let (sandbox, repo) = Sandbox::with_repository();
    add(&sandbox, &repo, "src/a.txt", CONFLICT);
    add(&sandbox, &repo, "b.txt", CONFLICT);

    sandbox
        .mh(&repo.join("src"), &["check", "conflicts"])
        .assert()
        .code(1)
        .stdout(predicates::str::starts_with("a.txt:1: ").and(contains("b.txt").not()));
    // How `mh run` passes a file outside of the directory of the task.
    sandbox
        .mh(&repo.join("src"), &["check", "conflicts", "../b.txt"])
        .assert()
        .code(1)
        .stdout(contains("../b.txt:1: "));
}

#[test]
fn a_misspelled_path_is_an_error() {
    let (sandbox, repo) = Sandbox::with_repository();
    add(&sandbox, &repo, "a.txt", "");

    sandbox
        .mh(&repo, &["check", "conflicts", "a.txt", "missing.txt"])
        .assert()
        .code(1)
        .stderr(contains("mise_hooks::check::not_tracked").and(contains("missing.txt")));
}

#[rstest]
#[case::name("generated.txt", false)]
#[case::extension("*.txt", false)]
#[case::directory("vendor/", false)]
#[case::path("/vendor/generated.txt", false)]
#[case::another_directory("/generated.txt", true)]
fn excluded_files_are_not_checked(#[case] pattern: &str, #[case] found: bool) {
    let (sandbox, repo) = Sandbox::with_repository();
    add(&sandbox, &repo, "vendor/generated.txt", CONFLICT);
    let check = |files: &[&str]| {
        let args = [&["check", "conflicts", "--exclude", pattern], files].concat();
        sandbox.mh(&repo, &args).assert().code(i32::from(found));
    };

    check(&[]);
    // The same on a hook, which passes the files.
    check(&["vendor/generated.txt"]);
}

#[test]
fn an_invalid_exclusion_is_an_error() {
    let (sandbox, repo) = Sandbox::with_repository();

    sandbox
        .mh(&repo, &["check", "conflicts", "--exclude", "{a"])
        .assert()
        .code(1)
        .stderr(contains("mise_hooks::check::invalid_exclude"));
}

#[test]
fn binary_and_deleted_files_have_no_conflict() {
    let (sandbox, repo) = Sandbox::with_repository();
    add(&sandbox, &repo, "a.bin", format!("\0\n{CONFLICT}"));
    add(&sandbox, &repo, "deleted.txt", CONFLICT);
    fs::remove_file(repo.join("deleted.txt")).unwrap();

    sandbox.mh_ok(&repo, &["check", "conflicts"]);
}

#[test]
fn a_file_above_the_limit_is_found() {
    let (sandbox, repo) = Sandbox::with_repository();
    add(&sandbox, &repo, "limit.txt", vec![b'a'; 500 * 1024]);
    add(&sandbox, &repo, "above.txt", vec![b'a'; 500 * 1024 + 1]);

    sandbox
        .mh(&repo, &["check", "large-files"])
        .assert()
        .code(1)
        .stdout("above.txt: 501 KiB\n")
        .stderr(contains("mise_hooks::check::large_files"));
    sandbox.mh_ok(&repo, &["check", "large-files", "--max-size", "501"]);
    sandbox.mh_ok(&repo, &["check", "large-files", "--exclude", "above.txt"]);
}

#[test]
fn a_submodule_is_only_refused_when_it_is_new() {
    let (sandbox, repo) = Sandbox::with_repository();
    install(
        &sandbox,
        &repo,
        "mh check new-submodules",
        "tags = ['hook:pre-commit', 'hook:files:none']",
    );
    // A user can ask Git to hide submodules.
    sandbox.git(&repo, &["config", "diff.ignoreSubmodules", "all"]);
    let module = repo.join("module");
    fs::create_dir(&module).unwrap();
    sandbox.git(&module, &["init", "--quiet"]);
    let commit = ["commit", "--quiet", "--allow-empty", "-m", "test"];
    sandbox.git(&module, &commit);
    sandbox.git(
        &repo,
        &["-c", "advice.addEmbeddedRepo=false", "add", "module"],
    );

    sandbox
        .git_command(&repo, &commit)
        .env("PATH", path_with_mh())
        .assert()
        .failure()
        .stderr(contains("module: new submodule"));

    sandbox.git(&repo, &["commit", "--quiet", "--no-verify", "-m", "test"]);
    sandbox.git(&module, &commit);
    sandbox.git(&repo, &["add", "--force", "module"]);
    sandbox.mh_ok(&repo, &["check", "new-submodules"]);
}

#[rstest]
#[case::default("main", &[], true)]
#[case::other_branch("feat/main", &[], false)]
#[case::name("trunk", &["--branch", "trunk"], true)]
#[case::replaced_default("main", &["--branch", "trunk"], false)]
#[case::pattern("release/1.0", &["--branch", "trunk", "--branch", "release/*"], true)]
fn a_protected_branch_refuses_commits(
    #[case] branch: &str,
    #[case] args: &[&str],
    #[case] refused: bool,
) {
    let (sandbox, repo) = Sandbox::with_repository();
    sandbox.git(&repo, &["checkout", "--quiet", "-B", branch]);
    // Git then writes the short name of the branch differently.
    sandbox.git(&repo, &["tag", branch]);
    let args = [&["check", "branch"], args].concat();

    let hook = sandbox
        .mh(&repo, &args)
        .env("MH_EVENT", "pre-commit")
        .assert()
        .code(i32::from(refused));
    if refused {
        hook.stderr(contains("mise_hooks::check::branch"));
    }

    // CI runs the same task on the branch, after the merge.
    sandbox
        .mh(&repo, &args)
        .env_remove("MH_EVENT")
        .assert()
        .success()
        .stderr(contains("not checked"));
}

#[test]
fn a_detached_head_is_not_a_protected_branch() {
    let (sandbox, repo) = Sandbox::with_repository();
    sandbox.git(&repo, &["checkout", "--quiet", "--detach"]);

    sandbox
        .mh(&repo, &["check", "branch"])
        .env("MH_EVENT", "pre-commit")
        .assert()
        .success();
}

#[test]
fn a_task_checks_the_staged_files_on_a_commit() {
    let (sandbox, repo) = Sandbox::with_repository();
    add(&sandbox, &repo, "old.txt", CONFLICT);
    sandbox.git(&repo, &["commit", "--quiet", "-m", "test"]);
    install(
        &sandbox,
        &repo,
        "mh check conflicts",
        "tags = ['hook:pre-commit']",
    );
    let commit = || {
        let mut command = sandbox.git_command(&repo, &["commit", "-m", "test"]);
        command.env("PATH", path_with_mh());
        command.assert()
    };

    add(&sandbox, &repo, "new file.txt", CONFLICT);
    commit()
        .failure()
        .stderr(contains("new file.txt:1: ").and(contains("old.txt").not()));

    add(&sandbox, &repo, "new file.txt", "resolved\n");
    commit().success();
}

#[test]
fn a_task_with_a_directory_finds_its_files_in_a_linked_worktree() {
    let (sandbox, repo) = Sandbox::with_repository();
    add(&sandbox, &repo, "sub/a.txt", CONFLICT);
    sandbox.git(&repo, &["commit", "--quiet", "-m", "test"]);
    install(
        &sandbox,
        &repo,
        "mh check conflicts",
        "dir = 'sub'\ntags = ['hook:pre-commit', 'hook:files:none']",
    );
    // Some developers ignore this file in all their repositories.
    sandbox.git(&repo, &["add", "--force", "mise.toml"]);
    sandbox.git(&repo, &["commit", "--quiet", "--no-verify", "-m", "test"]);
    let linked = sandbox.path("linked");
    sandbox.git(
        &repo,
        &["worktree", "add", "--quiet", linked.to_str().unwrap()],
    );

    // Git names its directory in the environment there, but not the worktree.
    sandbox
        .git_command(&linked, &["commit", "--allow-empty", "-m", "test"])
        .env("PATH", path_with_mh())
        .assert()
        .failure()
        .stderr(contains("a.txt:1: "));
}

/// Each check that corrects files, with an incorrect and a correct content.
#[rstest]
#[case::end_of_file(&["end-of-file"], "a\n\n", "a\n")]
#[case::trailing_whitespace(&["trailing-whitespace"], "a \n", "a\n")]
#[case::line_endings(&["line-endings"], "a\nb\nc\r\n", "a\nb\nc\n")]
#[case::windows_line_endings(&["line-endings", "--ending", "crlf"], "a\n", "a\r\n")]
#[case::byte_order_marker(&["byte-order-marker"], "\u{feff}a\n", "a\n")]
fn files_only_change_on_request_and_the_index_never_does(
    #[case] check: &[&str],
    #[case] incorrect: &str,
    #[case] correct: &str,
) {
    let (sandbox, repo) = Sandbox::with_repository();
    // Git would otherwise change the line endings itself on Windows.
    sandbox.git(&repo, &["config", "core.autocrlf", "false"]);
    add(&sandbox, &repo, "a.txt", incorrect);
    let binary = format!("{incorrect}\0");
    add(&sandbox, &repo, "a.bin", &binary);
    let args = [&["check"], check].concat();
    let content = |file| fs::read_to_string(repo.join(file)).unwrap();

    sandbox
        .mh(&repo, &args)
        .assert()
        .code(1)
        .stdout(contains("a.txt:").and(contains("a.bin").not()))
        .stderr(contains("mise_hooks::check::incorrect"));
    assert_eq!(content("a.txt"), incorrect);

    let fix = [&args[..], &["--fix"]].concat();
    // Fails, or Git would commit the version without the correction.
    sandbox
        .mh(&repo, &fix)
        .assert()
        .code(1)
        .stdout(contains("a.txt:"))
        .stderr(contains("mise_hooks::check::corrected"));
    assert_eq!(content("a.txt"), correct);
    assert_eq!(content("a.bin"), binary);
    let staged = sandbox.git(&repo, &["show", ":a.txt"]);
    assert_eq!(String::from_utf8(staged.stdout).unwrap(), incorrect);

    sandbox.mh_ok(&repo, &args);
    sandbox.mh_ok(&repo, &fix);
}

#[cfg(unix)]
#[test]
fn a_correction_keeps_the_permissions_and_does_not_follow_links() {
    use std::os::unix::fs::{PermissionsExt, symlink};

    let (sandbox, repo) = Sandbox::with_repository();
    add(&sandbox, &repo, "script.sh", "a \n");
    let script = repo.join("script.sh");
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    let outside = sandbox.path("outside.txt");
    fs::write(&outside, "a \n").unwrap();
    symlink(&outside, repo.join("link.txt")).unwrap();
    sandbox.git(&repo, &["add", "link.txt"]);

    sandbox
        .mh(&repo, &["check", "trailing-whitespace", "--fix"])
        .assert()
        .code(1);

    assert_eq!(fs::read_to_string(&script).unwrap(), "a\n");
    let mode = script.metadata().unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o755);
    assert_eq!(fs::read_to_string(&outside).unwrap(), "a \n");
}

#[test]
fn ordered_corrections_are_all_applied_and_stop_the_commit() {
    let (sandbox, repo) = Sandbox::with_repository();
    install(
        &sandbox,
        &repo,
        "mh check trailing-whitespace --fix",
        "tags = ['hook:pre-commit']\n\n[tasks.end]\nrun = 'mh check end-of-file --fix'\nwait_for = 'check'\ntags = ['hook:pre-commit']",
    );
    add(&sandbox, &repo, "a.txt", "a \n \n");
    let commit = || {
        let mut command = sandbox.git_command(&repo, &["commit", "-m", "test"]);
        command.env("PATH", path_with_mh());
        command.assert()
    };

    // The second task runs although the first one fails.
    commit()
        .failure()
        .stderr(contains("mise_hooks::run::staged_files_modified"));
    assert_eq!(fs::read_to_string(repo.join("a.txt")).unwrap(), "a\n");

    sandbox.git(&repo, &["add", "a.txt"]);
    commit().success();
}
